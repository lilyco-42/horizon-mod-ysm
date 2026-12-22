# Blender → Horizon YSM (experimental)

Tested on Linux with Blender 4.2.3 LTS and 5.0.1. Import external assets into Blender first, bind meshes to one armature,
face -Y with Z up, bake colors to active vertex colors or material slots and save a .blend.
No Blender runtime, raw GLB parser or Java loader is required in Horizon.

    tools/blender_steve/build.sh rig.blend blender.json

Use a fresh output path. Append --demo only for the Satou V3 rig to synthesize 12 test actions.
Otherwise matching bone Actions and NLA tracks are sampled independently.
Set `--fps 20` to match 20 Hz water keys; the target rate defaults to 12
(allowed 1–60). Frame count is rounded, then the effective rate is computed
from the original duration. Each loop omits the duplicate end key. Use a
single key for a static pose, or a span from 1/60 s to 20 s for a cycle.
Names are lowercased and must be unique. Static mesh: run export.py alone.

Blender 5 uses Action slots instead of `id_root`. Only channels matching this
armature determine an Action's interval. Separate ambiguous slots or use the
armature's exact name. NLA tracks use their own strip intervals. Bake custom
drivers first: the wrapper disables automatic script execution. Only process
trusted inputs; the Blender process and its scripts are not a sandbox.

For an in-memory, one-bone duration and isolation regression (no private rig):

    blender -b --factory-startup --disable-autoexec --python-exit-code 1 -P tools/blender_steve/test_actions.py

Caps: 32 MiB JSON, 30k vertices, 20k triangles, 256 bones, four influences per vertex.

Build with the repository's Horizon SDK. Public builds skip missing optional bakes;
supply ytrees/, yanims/ and baked_models/ before building for full legacy content.
With ysm_models enabled, put the file under the game working directory at
player_models/blender.json (back up an existing file first).
In third person use /ysm_blender load, /ysm_blender list, /ysm_blender play walk,
 /ysm_blender auto or /ysm_blender off. A failed reload keeps the previous avatar.
The native fallback maps idle, walk, run, ride, swim, swim_stand, climb, sleep, jump, sneak, fly,
swing_mainhand and swing_offhand, falling back to idle then rest.

### V3 motion rig

To upgrade the unanimated 19-joint V3 rig, use a new output filename for each step:

    blender -b --factory-startup --disable-autoexec Satou-Rig.blend --python-exit-code 1 -P tools/blender_steve/refit_v3.py -- Satou-Motion.blend
    tools/blender_steve/build.sh Satou-Motion.blend blender.json --demo

The migration is specific to this V3 rest pose and group layout. It adds
Spine, Pelvis, paired Blink, Pupil, Hem and HandLocator controls, plus Smile
and MouthOpen. The original remains untouched. Generic rigs do not need
this migration; export their existing Actions as above. The live solver
matches Root, Waist, Body, Head, Skirt, HairBack, HairEnds, and Left / Right
prefixes on Arm, ForeArm, Hand, Leg, LowerLeg and Foot.
See the [binding guide](../../docs/blender-retarget.md) for controls, motion
source paths, coverage limits and test instructions.

Local player only. CPU skinning, one tinted quad per triangle.
No UV image textures, PBR, cloth simulation or network sync.
Verify orientation, frame time, sprite availability and lighting in the target client before release.
