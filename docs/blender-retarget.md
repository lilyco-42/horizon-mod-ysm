# Live YSM binding for Blender avatars (4.3.1)

## Use

The local avatar owns its own mesh. The selected persona supplies motion, not
clothing, textures or extra objects. Put an exported `blender.json` under the game
working directory at `player_models/`. Only when that file is absent, the
legacy `horizon-mods/.horizon-mod-data/ysm_models/blender.json` is used.
This keeps the mesh out of the 64 KiB settings snapshot. To use external
motion, supply a matching YTR1/YAN2 pair for a built-in slug under
`player_models/ytree_models/` or `~/.local/share/horizon/player_models/ytree_models/`
before launch. The public package does not contain the reference assets.

1. In a world use `/ysm_blender load`. A bad reload leaves the previous mesh in place.
2. Press **O** or run `/ysm_gui`. Choose a motion source on the left and an
   animation on the right. Scroll, use ↑/↓ to step, Enter to restart, End for the last row and Home to
   return to automatic movement. O or Esc closes the panel.
3. `/ysm_anims walk` lists candidates. `/ysm_play walk`, `/ysm_action walk`,
   `/ysm_blender ysm walk` and a panel click share a single selection and clock.
   Numbers are one-based. Reselect to restart, including a held pose.
4. `/ysm_blender audit` counts matched source tracks and clips for this rig.
   `/ysm_blender status` reports the renderer, selection, mapped/active source
   tracks and elapsed time or held endpoint. **G** cycles idle gestures;
   **Y** changes the motion source and clears the previous selection.
   `/ysm_stop`, `/ysm_play auto` and `/ysm_blender auto` restore automatic playback.
5. Native Blender Actions are separate: `/ysm_blender list` and
   `/ysm_blender play walk`. `/ysm_blender off` returns to the ordinary renderer.

## Water playback and timing

**Goal.** Keep the player's current water posture, actual limb motion and preview
selection in agreement. A slot number alone is not an animation name.

- On the local client, water contact plus the short swim pose triggers `swim`.
  Standing in deep water uses `swim_stand`; shallow ground contact, gliding,
  mounting, sleeping and creative flight are not swimming. In the pool, hold
  forward, then sprint while submerged. Release both to tread. Walk out to resume land motion.
- In the O panel inspect `/ysm_anims swim` results using the same IDs as
  `/ysm_play swim` and `/ysm_action swim_stand`. Moving, jumping, sneaking or
  changing water state in gameplay releases a manual preview. On dry land the
  standing camera previews a prone swim with a render-only vertical offset.
- **Design.** Prefer exact, case-insensitive YSM names; for stroke, accept a
  moving legacy slot 29 only if it is not a duplicate of a differently named
  action. The regression fixture had `fly` there. Synthesize only missing
  cycles for a rig with a usable root, head, arms and legs. Append them after the
  original IDs, mark them built-in and exclude them from authored coverage.
  The 89-entry fixture therefore has 91 playable rows, with two 15-track
  supplements. This does not mean that all 89 source clips are fully mapped.
- Loops start on state entry. The built-in stroke lasts 1.2 s (24 intervals),
  tread 1.6 s (32 intervals). YSM includes the closing key; looping Blender
  JSON does not. Blend across the waterline for 0.16 s, not on every stroke
  frame. Passive held items follow the hands. Active use, swings, damage
  and death still have their own layers or priority.
- `/ysm_blender play swim` explicitly requests a baked native Action, **not**
  the YSM library. It needs that Action in `blender.json`. Rigid native
  keys interpolate around their rest pivot; non-rigid keys retain affine
  scale. Neither this nor local prediction transmits the avatar to other clients.

## What is bound

The old conversion chose one rotation per role and looped a 24 Hz matrix bake.
The live solver reads source-local rotation, translation and scale at the
current time. Named previews play a repeat as a loop and hold the endpoint of
non-repeating clips until reset. They do not blend in gaze or inventory poses
from the player. Automatic mode uses the normal YSM player layers, including
gaze, arm use, attack and swing; an unavailable base can fall back to a baked
Blender Action. Item sockets use the same world transforms as the mesh.

- Blender rest coordinates: Z up, -Y forward. Position channels use
  `(-x, z, y)` in target units calibrated from the hip, then head height.
  Rotation is `P * EulerZYX * P^-1`, where P exchanges Y and Z.
- Walk the full YTR1 parent chain, including helpers without a matching target.
  If B is a parent's world bind rotation and C is a child's world bind rotation,
  the child's delta is `B * R(rest + animation) * S * inverse(C)`. Apply around
  the corresponding target rest pivot. A direct bone consumes the accumulated
  **world** delta once; unbound children inherit the target parent.
- Root, waist (AllBody), lower spine (UpBody), chest (UpperBody), pelvis
  (DownBody), head, arms, forearms, hands, hand locators, upper/lower legs and
  feet remain independent. Ankle and shoe helpers can share the foot pivot.
  Default V3 naming is documented in the [export guide](../tools/blender_steve/README.md).
- Paired lids, pupils and mouth toggles need matching facial controls. Hem
  controls follow the thighs; long hair can follow a paired hair driver.
  These are target-specific adaptations, not a cloth or facial physics engine.
- Use dual-quaternion skinning for rigid influences to avoid collapsing elbows.
  Use affine weights for scale/stretch. A post-skin floor correction handles
  small ground mismatches and preserves running airtime. It is not foot IK.
- The count is per **active source bone track**, not per target joint or
  per sample. A pose can be fixed over time and still differ from rest.
  Costume toggles, unattached effects, props and expressions with no target
  do not become human joints. A zero-coverage selection either uses a same-name
  native clip or reports an error without discarding the current action.
  Partial coverage does not imply exact visual correspondence.

## Regression checks

The pinned native CI builds the plugin and runs asset-independent tests for
hierarchy, rest transforms, FK parity, elapsed time, import validation, skinning,
grounding, expressions and stop behavior. No source models are required.
In a disposable native SDK test checkout set `BLENDER_DEMO` to an absolute path
to the migrated V3 JSON, `AVATAR_QA` to a writable scratch directory, and load
the ten local source pairs. Run the generated test binary with
`--include-ignored --test-threads=1`. The additional checks produce:

- `audit.tsv`: mapping and sparse pose samples for all available source clips.
- `skin.tsv`: every authored frame for the local 89-clip regression fixture,
  with active/bound tracks, vertical bounds, maximum displacement from the
  first frame and from neutral. Distances are in game blocks at 100% scale.
- `water.tsv`: bilateral hand and foot displacement, prone/upright spine
  checks and bound/active water tracks for each available rig. Built-ins
  additionally check the skinned floor before any contact correction.

Inspect the resulting in-game pose as well as these numbers. The private V3
fixture and its animations are not part of the repository.
