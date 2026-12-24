# Makes the models of Home in 3D, one file for each part. Blender runs it without a window; name the parts to make only those:
#   blender -b --factory-startup --python town/blender/make.py -- town/looks/cosy notebook health

import importlib
import os
import random
import sys

import bmesh
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
from shapes import LIGHTS, PRINTS
from squeeze import squeeze

PARTS = ['desk', 'television', 'record-player', 'notebook', 'health', 'money', 'clock', 'calendar', 'weather', 'moods']


# Everything in it becomes one object under that name.
def join(name, things):
    bpy.ops.object.select_all(action='DESELECT')
    for thing in things:
        thing.select_set(True)
    bpy.context.view_layer.objects.active = things[0]
    bpy.ops.object.convert(target='MESH')
    bpy.ops.object.join()
    made = bpy.context.view_layer.objects.active
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    made.name = made.data.name = name
    return made


def outward(made):
    bpy.context.view_layer.objects.active = made
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode='OBJECT')


# How much of the sky each corner sees, kept in the model, so things sit on the ground softly.
def shade(made, hidden):
    if hidden:
        hidden.hide_render = True
    bpy.ops.object.select_all(action='DESELECT')
    made.select_set(True)
    bpy.context.view_layer.objects.active = made
    # Big flat faces need corners in their middle to be shaded there.
    bpy.ops.object.mode_set(mode='EDIT')
    for longest in (0.7, 0.36, 0.2):
        bpy.ops.mesh.select_all(action='SELECT')
        bpy.ops.mesh.quads_convert_to_tris()
        edit = bmesh.from_edit_mesh(made.data)
        long = [edge for edge in edit.edges if edge.calc_length() > longest]
        bmesh.ops.subdivide_edges(edit, edges=long, cuts=1)
        bmesh.update_edit_mesh(made.data)
    bpy.ops.object.mode_set(mode='OBJECT')
    kept = made.data.color_attributes.new(name='shade', type='BYTE_COLOR', domain='CORNER')
    made.data.color_attributes.active_color = kept
    made.data.color_attributes.render_color_index = 0
    bpy.ops.object.bake(type='AO', target='VERTEX_COLORS')
    # Every corner of a point gets the same, or the edges look dotted. Never quite black, and a little warm.
    mesh = made.data
    sums = [[0.0, 0] for _ in mesh.vertices]
    for corner, loop in zip(kept.data, mesh.loops):
        sums[loop.vertex_index][0] += corner.color[0]
        sums[loop.vertex_index][1] += 1
    for corner, loop in zip(kept.data, mesh.loops):
        light, many = sums[loop.vertex_index]
        seen = min(1.0, light / many * 1.12)
        corner.color = [0.42 + 0.58 * seen, 0.36 + 0.64 * seen, 0.38 + 0.62 * seen, 1]


def make(name, to):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    random.seed(name)
    PRINTS.clear()
    LIGHTS.clear()
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.samples = 48
    world = bpy.data.worlds.new('world')
    world.light_settings.distance = 1.1
    scene.world = world

    part = importlib.import_module(name.replace('-', '_'))
    part.build()
    prints = [thing for thing in bpy.data.objects if thing.name in PRINTS]
    made = join(name, [thing for thing in bpy.data.objects if thing.name not in PRINTS])
    outward(made)
    # Glass is seen through, so it stays out of the shading and is a thing of its own.
    glass = getattr(part, 'glass', None)
    on_it = join('prints', prints) if prints else None
    shade(made, on_it)
    if on_it:
        outward(on_it)
        on_it.hide_render = False
        shade(on_it, None)
        made = join(name, [made, on_it])
    # Flat sides look flat, right up to their round corners.
    made.modifiers.new('flat', 'WEIGHTED_NORMAL').keep_sharp = True
    # Nothing has a picture round it but what live.js draws on.
    while made.data.uv_layers:
        made.data.uv_layers.remove(made.data.uv_layers[0])
    before = set(bpy.data.objects)
    if glass:
        glass()
        clear = join('glass', [thing for thing in bpy.data.objects if thing not in before])
        outward(clear)
        clear.parent = made
    # The bits live.js moves or draws on: their name, where they are, and what they are made of.
    for live, at, build in getattr(part, 'LIVE', []):
        before = set(bpy.data.objects)
        build()
        moved = join(live, [thing for thing in bpy.data.objects if thing not in before])
        moved.parent = made
        x, y, z = at
        moved.location = (x, -z, y)
    for (x, y, z), colour, strong in LIGHTS:
        lamp = bpy.data.objects.new(f'light {colour} {strong}', None)
        bpy.context.collection.objects.link(lamp)
        lamp.parent, lamp.location = made, (x, -z, y)
    file = os.path.join(to, f'{name}.glb')
    bpy.ops.export_scene.gltf(
        filepath=file, export_format='GLB', export_yup=True, export_apply=True,
        export_animations=False, export_vertex_color='ACTIVE', export_all_vertex_colors=False, export_active_vertex_color_when_no_material=True,
    )
    alike = squeeze(file)
    print(f'[town] {name}: {len(made.data.polygons)} faces, drawn in {alike}, {os.path.getsize(file) / 1e6:.1f} MB')


words = sys.argv[sys.argv.index('--') + 1:]
os.makedirs(words[0], exist_ok=True)
for name in words[1:] or PARTS:
    make(name, os.path.abspath(words[0]))
