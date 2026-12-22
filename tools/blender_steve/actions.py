"""Blender 4.2 / 5.0: blender -b rig.blend --python-exit-code 1 -P actions.py -- model.json [--demo] [--fps N]

Export matching Actions and isolated NLA tracks with evaluated constraints.
Run in a fresh background process; no changes saved to the Blender file.
"""
import argparse
import json
import math
import os
import sys
import tempfile
from pathlib import Path
import bpy
from mathutils import Matrix, Quaternion

FPS = 12


def demo(rig):
    """Create in-memory actions for the Blender Steve example skeleton."""
    if rig.animation_data.action or rig.animation_data.nla_tracks:
        raise ValueError('--demo requires an unanimated example rig')
    for name, count in [('idle', 30), ('walk', 12), ('run', 8), ('sneak', 18),
                        ('jump', 10), ('swim', 12), ('ride', 18), ('swing_mainhand', 8),
                        ('climb', 12), ('fly', 18), ('sleep', 24), ('swing_offhand', 8)]:
        act = bpy.data.actions.new(name)
        rig.animation_data.action = act
        for i in range(count + 1):
            phase = 2 * math.pi * i / count
            s, c = math.sin(phase), math.cos(phase)
            pulse = (1 - c) / 2
            pitch = dict(Head=2*s, HairBack=3*c, HairEnds=5*s, Body=1.5*s)
            drop = 0
            for side, sign in [('Left', 1), ('Right', -1)]:
                wave = sign*s
                if name in ('walk', 'run'):
                    amp = 27 if name == 'walk' else 43
                    pitch.update(Body=amp*.17, Skirt=-abs(s)*amp*.32)
                    pitch[side+'Leg'] = amp*wave
                    pitch[side+'LowerLeg'] = max(0, sign*c)*amp
                    pitch[side+'Arm'] = -amp*wave
                    pitch[side+'ForeArm'] = -amp*.55
                    drop = -.21*c*c
                elif name == 'sneak':
                    pitch.update(Body=23, Head=-20+2*s, Skirt=-22)
                    pitch[side+'Leg'], pitch[side+'LowerLeg'] = -30, 62
                    drop = -.86
                elif name == 'jump':
                    pitch[side+'Arm'] = -50*pulse
                    pitch[side+'Leg'] = (-18+12*sign)*pulse
                    pitch[side+'LowerLeg'] = 32*pulse
                elif name in ('swim', 'fly', 'sleep'):
                    pitch.update(Waist=90 if name != 'sleep' else -90,
                                 Head=0 if name == 'sleep' else -53+3*s)
                    drop = -6.0
                    if name != 'sleep':
                        pitch[side+'Arm'] = -158 + 20*wave
                        pitch[side+'Leg'] = wave*(18 if name == 'swim' else 5)
                elif name == 'ride':
                    pitch.update(Skirt=-65)
                    pitch[side+'Leg'], pitch[side+'LowerLeg'] = -78, 65
                    pitch[side+'Arm'] = -32
                elif name == 'climb':
                    pitch[side+'Arm'] = -117 + 45*wave
                    pitch[side+'Leg'] = -28 - 27*wave
                    pitch[side+'LowerLeg'] = 28 + 27*wave
                elif name == ('swing_mainhand' if sign < 0 else 'swing_offhand'):
                    pitch[side+'Arm'] = -105*pulse
                    pitch[side+'ForeArm'] = -32*pulse
            for bone in rig.pose.bones:
                rest = bone.bone.matrix_local.to_quaternion()
                bone.rotation_mode = 'QUATERNION'
                q = Quaternion((1, 0, 0), math.radians(pitch.get(bone.name, 0)))
                bone.rotation_quaternion = rest.inverted() @ q @ rest
                bone.keyframe_insert('rotation_quaternion', frame=i, group=bone.name)
            root = rig.pose.bones['Root']
            root.location = (0, drop, 0)
            root.keyframe_insert('location', frame=i)
        rig.animation_data.action = None
        yield act


def bone_actions(rig, actions):
    """Select the actual rig slot. A second object's keys must not set our period."""
    paths = tuple(b.path_from_id() + '.' for b in rig.pose.bones)
    for act in actions:
        if not hasattr(act, 'slots'):  # Blender 4.2 legacy actions
            if act.id_root == 'OBJECT' and any(f.data_path.startswith(paths) for f in act.fcurves):
                yield act, None, act.frame_range
            continue
        matches = []
        for slot in act.slots:
            if slot.target_id_type != 'OBJECT':
                continue
            ranges = [curve.range() for layer in act.layers for strip in layer.strips
                      if strip.type == 'KEYFRAME' and (bag := strip.channelbag(slot))
                      for curve in bag.fcurves if curve.data_path.startswith(paths)]
            if ranges:
                interval = (min(r[0] for r in ranges), max(r[1] for r in ranges))
                matches.append((act, slot, interval))
        if len(matches) > 1:
            matches = [m for m in matches if m[1].name_display == rig.name]
            if len(matches) != 1:
                raise ValueError(f'{act.name}: ambiguous armature slots; split the Action')
        yield from matches


def main():
    args = argparse.ArgumentParser()
    args.add_argument('file', type=Path)
    args.add_argument('--demo', action='store_true')
    args.add_argument('--fps', type=int, default=FPS, metavar='1..60')
    opts = args.parse_args(sys.argv[sys.argv.index('--')+1:])
    if not 1 <= opts.fps <= 60:
        args.error('--fps must be in 1..60')
    data = json.loads(opts.file.read_text())
    scene = bpy.context.scene
    rig, = [o for o in scene.objects if o.type == 'ARMATURE']
    rig.data.pose_position = 'POSE'
    ad = rig.animation_data_create()
    names = [b[0] for b in data['bones']]
    inv = [(rig.matrix_world @ rig.data.bones[n].matrix_local).inverted() for n in names]
    rate = FPS if opts.demo else scene.render.fps/scene.render.fps_base
    clips = {}

    def sample(label, start, end):
        label = label.strip().lower()
        if not label or label in clips:
            raise ValueError('Empty or duplicate clip: '+label)
        seconds = (end - start) / rate
        if not 0 <= seconds <= 20:
            raise ValueError(f'{label}: expected 0..20 seconds; split longer clips')
        # A positive loop needs two distinct samples and the runtime
        # accepts 1..120 Hz. A zero-span key is a static pose.
        if 0 < seconds < 1 / 60 - 1e-8:
            raise ValueError(f'{label}: action shorter than 1/60 second')
        count = max(2, math.ceil(seconds), round(seconds * opts.fps)) if seconds else 1
        # The end is the start of the next cycle. Preserve that time even
        # when a 1.2s stroke rounds from 14.4 to 14 samples at 12 Hz.
        fps = min(120, count / seconds) if seconds else opts.fps
        frames = []
        for j in range(count):
            t = start + (end-start)*j/count
            scene.frame_set(math.floor(t), subframe=t-math.floor(t))
            obj = rig.evaluated_get(bpy.context.evaluated_depsgraph_get())
            frame = []
            for n, base in zip(names, inv):
                m = obj.matrix_world @ obj.pose.bones[n].matrix @ base
                frame.append([round(m[r][k], 7) for r in range(3) for k in range(4)])
            frames.append(frame)
        clips[label] = dict(fps=fps, frames=frames)

    def reset():
        ad.action = None
        ad.use_nla = False
        for b in rig.pose.bones:
            b.matrix_basis = Matrix.Identity(4)

    candidates = list(demo(rig)) if opts.demo else bpy.data.actions
    for act, slot, interval in bone_actions(rig, candidates):
        reset()
        ad.action = act
        if slot is not None:
            ad.action_slot = slot
        sample(act.name, *interval)
    for track in ad.nla_tracks:
        track.is_solo = False
        track.mute = True
    for track in ad.nla_tracks:
        if not track.strips:
            continue
        reset()
        ad.use_nla = True
        track.mute = False
        label = track.name.strip().lower()
        if label in clips:
            label = 'nla_'+label
        sample(label, track.strips[0].frame_start, track.strips[-1].frame_end)
        track.mute = True
    if not clips:
        raise ValueError('No bone Actions or NLA tracks')
    data['clips'] = clips
    buf = json.dumps(data, allow_nan=False, separators=(',', ':'))
    with tempfile.NamedTemporaryFile(mode='w', dir=opts.file.parent, delete=False) as out:
        out.write(buf)
    os.replace(out.name, opts.file)
    print('Blender Steve clips:', list(clips))


if __name__ == '__main__':
    main()
