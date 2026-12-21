"""Non-destructive, optional Satou V3 rig migration for the motion bridge.

blender -b Satou-Rig.blend --python-exit-code 1 -P refit_v3.py -- new.blend
Uses V3 rest coordinates. Does not import external models or animation data.
"""
from pathlib import Path
import math
import os
import sys
import tempfile
import bpy


def smooth(a, b, value):
    t = min(1., max(0., (value - a) / (b - a)))
    return t*t*(3 - 2*t)


def extend(rig):
    bpy.ops.object.select_all(action='DESELECT')
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode='EDIT')
    bones = rig.data.edit_bones

    def joint(name, parent, head, tail):
        if name in bones:
            raise ValueError('Already migrated: ' + name)
        b = bones.new(name)
        b.head, b.tail, b.parent = head, tail, bones[parent]
        return b

    bones['Body'].parent = joint('Spine', 'Waist', (0, 0, 7.02), (0, 0, 8.6))
    hip = joint('Pelvis', 'Waist', (0, 0, 7.02), (0, 0, 6.35))
    bones['Skirt'].parent = hip
    joint('Smile', 'Head', (0, -.78, 11.98), (0, -.78, 12.08))
    joint('MouthOpen', 'Head', (0, -.62, 11.98), (0, -.62, 12.08))
    for side, s in [('Right', -1), ('Left', 1)]:
        bones[side+'Leg'].parent = hip
        joint(side+'Blink', 'Head', (s*.39, -.84, 12.392), (s*.39, -.84, 12.68))
        joint(side+'Pupil', side+'Blink', (s*.39, -.84, 12.418), (s*.39, -.84, 12.56))
        joint(side+'Hem', 'Skirt', (s*.62, 0, 7.02), (s*.62, 0, 6.27))
        socket = joint(side+'HandLocator', side+'Hand',
                       (s*2.18, -.16, 6.77), (s*2.18, -.16, 6.48))
        socket.use_deform = False
    bpy.ops.object.mode_set(mode='OBJECT')


def refit(obj):
    group = obj.users_collection[0].name[:2]
    name = obj.name.split('.')[0]
    vs = obj.data.vertices
    if not vs:
        return
    world = obj.matrix_world
    side = 'Left' if (world @ vs[0].co).x > 0 else 'Right'
    if group == '01' and name.startswith(('Iris', 'Catchlight', 'Velvet lashes', 'Wing', 'Crease')):
        # Only the eyes follow the blink, never the facial surface, hair or brows.
        pupil = name.startswith(('Iris', 'Catchlight')) and name != 'Iris • 0'
        obj.vertex_groups['Head'].name = side+('Pupil' if pupil else 'Blink')
    elif group == '01' and name == 'Smile':
        obj.vertex_groups['Head'].name = 'Smile'
    elif group == '03' and name.startswith('Skirt'):
        base = obj.vertex_groups['Skirt']
        left, right = [obj.vertex_groups.new(name=n+'Hem') for n in ('Left', 'Right')]
        for v in vs:
            x, _, z = world @ v.co
            weight = 1 - smooth(6.46, 7.66, z)
            fac = smooth(-.48, .48, x)
            for g, w in [(base, 1-weight), (left, weight*fac), (right, weight*(1-fac))]:
                g.add([v.index], w, 'REPLACE')
    elif group == '03' and 'Body' in obj.vertex_groups:
        base = obj.vertex_groups['Body']
        if min((world @ v.co).z for v in vs) > 9.55:
            return
        spine = obj.vertex_groups.new(name='Spine')
        waist = obj.vertex_groups.new(name='Waist')
        for v in vs:
            z = (world @ v.co).z
            chest = smooth(7.98, 9.55, z)
            hips = 1 - smooth(7.18, 8.12, z)
            for g, w in [(base, chest), (spine, 1-hips-chest), (waist, hips)]:
                g.add([v.index], max(0., w), 'REPLACE')


def mouth(rig):
    """A small, curved mouth insert behind the face at rest; never replace the head."""
    smile = bpy.data.objects['Smile']
    mesh = bpy.data.meshes.new('Mouth insert')
    count = 24
    verts = [(0, -.62, 11.98)]
    for i in range(count):
        t = 2*math.pi*i/count
        x, z = .108*math.cos(t), .064*math.sin(t)
        verts.append((x, -.62 - .365*z + .60*x*x, 11.98 + z))
    mesh.from_pydata(verts, [], [(0, 1+i, 1+(i+1) % count) for i in range(count)])
    mesh.materials.append(smile.data.materials[0])
    mesh.update()
    obj = bpy.data.objects.new('Mouth insert', mesh)
    smile.users_collection[0].objects.link(obj)
    obj.vertex_groups.new(name='MouthOpen').add(list(range(count+1)), 1., 'REPLACE')
    obj.modifiers.new('Satou skin', 'ARMATURE').object = rig
    obj.parent = rig
    obj.matrix_world.identity()


def main(target):
    if target.suffix != '.blend' or target.exists():
        raise ValueError('Choose a new .blend path')
    rig, = [o for o in bpy.context.scene.objects if o.type == 'ARMATURE']
    if len(rig.data.bones) != 19 or abs(rig.data.bones['Head'].head_local.z-11.6) > .001:
        raise ValueError('Expected the 19-joint V3 rest rig')
    extend(rig)
    for obj in bpy.context.scene.objects:
        if obj.type == 'MESH' and obj.find_armature() == rig:
            refit(obj)
            for v in obj.data.vertices:
                if abs(sum(g.weight for g in v.groups)-1.) > .001:
                    raise ValueError(f'Invalid skin: {obj.name}:{v.index}')
    mouth(rig)
    with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
        out = os.path.join(tmp, 'refit.blend')
        bpy.ops.wm.save_as_mainfile(filepath=out, copy=True, relative_remap=False)
        os.link(out, target)


if __name__ == '__main__':
    main(Path(sys.argv[sys.argv.index('--')+1]).resolve())
