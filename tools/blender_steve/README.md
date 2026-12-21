# Blender → Horizon YSM (experimental)

Use Blender 4.2.3. Import external assets into Blender first, bind meshes to one armature,
face -Y with Z up, bake colors to active vertex colors or material slots and save a .blend.
No Blender runtime, raw GLB parser or Java loader is required in Horizon.

    tools/blender_steve/build.sh rig.blend blender.json

Use a fresh output path. Append --demo only for the Satou V3 rig to synthesize 12 test actions.
Otherwise matching Actions and NLA tracks are sampled independently at 12 Hz
(max 20 seconds each, unique lowercase names). Static export: run export.py alone.
Caps: 32 MiB JSON, 30k vertices, 20k triangles, 256 bones, four influences per vertex.

Build with the repository's Horizon SDK. Public builds skip missing optional bakes;
supply ytrees/, yanims/ and baked_models/ before building for full legacy content.
With ysm_models enabled, put the file under the game working directory at
horizon-mods/.horizon-mod-data/ysm_models/blender.json (back up an existing file first).
In third person use /ysm_blender load, /ysm_blender list, /ysm_blender play walk,
 /ysm_blender auto or /ysm_blender off. A failed reload keeps the previous avatar.
Auto maps idle, walk, run, ride, swim, climb, sleep, jump, sneak, fly,
swing_mainhand and swing_offhand, falling back to idle then rest.

Test: BLENDER_DEMO="$PWD/blender.json" cargo test blender_steve -- --include-ignored

Local player only. CPU matrix interpolation, loop playback, one tinted quad per triangle.
No UV image textures, PBR, cloth simulation, item sockets or network sync.
Verify orientation, frame time, sprite availability and lighting in the target client before release.
