"""Blender 4.2: blender -b rig.blend --python-exit-code 1 -P export.py -- avatar.json

Export one armature and its visible, bound meshes at rest. Coordinates and
bone heads stay in Blender world space. Bake textures to vertex colors or
material slots first: this bridge sends one RGB value per triangle.
"""
import json
import os
import sys
import tempfile
from pathlib import Path

import bpy


def rgb(color):
    def channel(v):
        v = max(0, min(1, v))
        return round(255 * (12.92*v if v < 0.0031308 else 1.055*v**(1/2.4)-0.055))
    return sum(channel(color[i]) << (16-8*i) for i in range(3))


def base_color(material):
    if not material:
        return 0xffffff
    if material.node_tree and (bpy.app.version >= (5, 0, 0) or material.use_nodes):
        for node in material.node_tree.nodes:
            if node.type == 'BSDF_PRINCIPLED':
                return rgb(node.inputs['Base Color'].default_value)
    return rgb(material.diffuse_color)


def export(target):
    scene = bpy.context.scene
    rigs = [o for o in scene.objects if o.type == 'ARMATURE']
    if len(rigs) != 1:
        raise ValueError('Expected one armature in scene')
    rig = rigs[0]
    rig.data.pose_position = 'REST'
    graph = bpy.context.evaluated_depsgraph_get()
    bones = [[b.name, b.parent.name if b.parent else '', list(rig.matrix_world @ b.head_local)]
             for b in rig.data.bones]
    names = {b[0] for b in bones}
    objects = [o for o in scene.objects if o.type == 'MESH' and not o.hide_render
               and o.find_armature() == rig]
    if not objects:
        raise ValueError('No bound meshes found')
    budgets = []
    for o in objects:
        size = len(o.evaluated_get(graph).data.loop_triangles)
        detail = o.name.lower().startswith(('iris', 'lash', 'velvet', 'eye', 'satou', 'smile', 'catchlight'))
        budgets.append((size, min(size, 42 if detail else 16)))
    free = max(0, 12000 - sum(floor for _, floor in budgets))
    ratio = min(1, free / max(1, sum(n-floor for n, floor in budgets)))
    for o, (size, floor) in zip(objects, budgets):
        if size > max(floor, 4) and ratio < 1:
            dec = o.modifiers.new('Export only LOD', 'DECIMATE')
            dec.use_collapse_triangulate = True
            dec.ratio = (floor + ratio*(size-floor))/size
    graph.update()
    vertices, triangles = [], []
    for o in objects:
        evaluated = o.evaluated_get(graph)
        world = evaluated.matrix_world
        flip = world.to_3x3().determinant() < 0
        mesh = evaluated.data
        colors = [base_color(slot.material) for slot in evaluated.material_slots] or [0xffffff]
        attr = mesh.color_attributes.active_color
        groups = {g.index:g.name for g in o.vertex_groups if g.name in names}
        mapping = {}
        for tri in mesh.loop_triangles:
            if tri.area <= 0:
                continue
            indices = []
            for index in tri.vertices:
                if index not in mapping:
                    v = mesh.vertices[index]
                    pairs = sorted(((groups[g.group], g.weight) for g in v.groups
                                    if g.group in groups and g.weight > 0),
                                   key=lambda pair: -pair[1])[:4]
                    total = sum(w for _, w in pairs)
                    if not total:
                        raise ValueError(f'Unweighted vertex: {o.name}:{index}')
                    mapping[index] = len(vertices)
                    vertices.append([*(world @ v.co), [[n, w/total] for n,w in pairs]])
                indices.append(mapping[index])
            if flip:
                indices.reverse()
            color = colors[tri.material_index]
            if attr is not None:
                samples = tri.vertices if attr.domain == 'POINT' else tri.loops
                color = rgb([sum(attr.data[k].color[c] for k in samples)/3 for c in range(3)])
            triangles.append([*indices, color])
    if not 0 < len(triangles) <= 20000:
        raise ValueError(f'{len(triangles)} triangles: simplify in Blender before export')
    with tempfile.NamedTemporaryFile('w', encoding='utf8', dir=target.parent, delete=False) as out:
        try:
            json.dump(dict(vertices=vertices, triangles=triangles, bones=bones), out,
                      separators=(',', ':'), allow_nan=False, ensure_ascii=False)
        except Exception:
            os.unlink(out.name)
            raise
    os.replace(out.name, target)
    print('Blender Steve:', len(vertices), 'vertices,', len(triangles), 'triangles,', len(bones), 'bones')


if __name__ == '__main__':
    export(Path(sys.argv[sys.argv.index('--')+1]).resolve())
