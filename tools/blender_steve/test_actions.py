"""Blender -b --factory-startup --python-exit-code 1 -P test_actions.py

Construct original one-bone curves entirely in memory. No .blend or game assets.
"""
import json
import math
from pathlib import Path
import sys
import tempfile

import bpy


def fixture():
    scene = bpy.context.scene
    scene.render.fps, scene.render.fps_base = 20, 1
    bpy.ops.object.armature_add()
    rig = bpy.context.object
    ad = rig.animation_data_create()
    bone = next(iter(rig.pose.bones))
    action = bpy.data.actions.new('swim')
    if hasattr(action, 'slots'):
        # The first slot is a different object, with a 10-second timeline.
        other = bpy.data.objects.new("Prop", None)
        obj_ad = other.animation_data_create()
        prop = action.slots.new("OBJECT", other.name)
        obj_ad.action, obj_ad.action_slot = action, prop
        for t in [0, 200]:
            other.keyframe_insert("location", frame=t)
        slot = action.slots.new("OBJECT", rig.name)
        ad.action, ad.action_slot = action, slot
    else:
        ad.action = action
    for frame, y in [(0, 0), (12, 1), (24, 0)]:
        bone.location.y = y
        bone.keyframe_insert(data_path="location", frame=frame)
    ad.action = None
    track = ad.nla_tracks.new()
    track.name = "twice"
    strip = track.strips.new("swim", 0, action)
    if hasattr(action, 'slots'):
        strip.action_slot = slot
    strip.action_frame_start, strip.action_frame_end = 0, 24
    strip.repeat = 2
    return bone.name


def main():
    assert bpy.app.background and not bpy.data.filepath, "Use a fresh background process"
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import actions

    bone = fixture()
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "avatar.json"
        out.write_text(json.dumps({"bones": [[bone, "", [0, 0, 0]]]}))
        sys.argv = [sys.argv[0], "--", str(out)]
        actions.main()
        clips = json.loads(out.read_text())["clips"]
        assert set(clips) == {"swim", "twice"}, clips.keys()
        for name, seconds in [("swim", 1.2), ("twice", 2.4)]:
            clip = clips[name]
            frames = clip["frames"]
            duration = len(frames) / clip["fps"]
            assert math.isclose(duration, seconds, abs_tol=1e-6), (name, duration)
            travel = [math.dist(f[0][3::4], frames[0][0][3::4]) for f in frames]
            assert max(travel) > 0.95, (name, travel)
            if name == "twice":
                assert travel[len(travel) // 2] < 0.05, travel
            print("Verified", name, len(frames), duration, max(travel))

        # Rounding at the minimum rate must not create a one-frame swim
        # or an fps below the game loader's 1 Hz minimum.
        sys.argv += ["--fps", "1"]
        actions.main()
        slow = json.loads(out.read_text())["clips"]
        for name, seconds in [("swim", 1.2), ("twice", 2.4)]:
            clip = slow[name]
            count = len(clip["frames"])
            assert count >= 2 and 1 <= clip["fps"] <= 120
            assert math.isclose(count / clip["fps"], seconds, abs_tol=1e-6)
            print("Verified low rate", name, count, seconds)


if __name__ == "__main__":
    main()
