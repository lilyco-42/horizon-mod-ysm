# horizon-mod-ysm (`ysm_models` v4.3.1)

Standalone **Horizon** native mod with a Rust adaptation of **Yes Steve Model** (`YesSteveModel-Native` + `YesSteveModel`, Apache-2.0).

## Features
- [Live Blender avatar binding](docs/blender-retarget.md): use the O panel, YSM clips, automatic motion and two hand sockets on a local skinned mesh
- Authored swimming and treading take priority. A usable humanoid rig missing either clip gets a labeled, local fallback. [Rust / Blender evaluation (中文)](docs/blender-rust-bridge.zh-CN.md)
- Hierarchical bone-tree renderer (`euler_zyx`, `PoseStack`, `ModelState`, Bedrock `(-X, +Y, -Z)` Euler convention)
- 30-slot `.yanim` player (`idle / walk / run / sneak / jump / ride / swim / extra0..7 / arm.animation.json`)
- Real 3D held-item rendering in both hands (`ThirdPersonRightHand` / `ThirdPersonLeftHand`)
- Horse/vehicle riding detection (`ride` pose) + silky cross-fade blending + left-click swing overlay
- Hot-loadable CC0 models via `O` preview panel; shared YSM compiler lives in the `lilyco-horizon` monorepo

## Build & Install
```bash
horizon-launcher native-build \
  --version nightly-2026-11-20-0a875da \
  --trust-native-code .
```

## Controls
- `Y`: Cycle 3D YSM model
- `G`: Cycle gestures. `/ysm_play <name or 1-based ID>`: Preview an action. `/ysm_stop` or `/ysm_play 0`: Resume automatic motion.
- `O`: Action panel. ↑/↓ select, Enter restarts, End jumps to the last entry, Home restores automatic motion.
- `/ysm_anims swim`: Find water actions. In deep water, start sprint-swimming for `swim`; stop sprint-swimming for `swim_stand`. Merely walking underwater is not a horizontal swim.
- `W/A/S/D`, `Shift`, `Ctrl`, `Space`, `Left Click`, `Mount Horse`: Automatic animations & 3D held items

Part of the [lilyco-horizon](https://github.com/lilyco-42/lilyco-horizon) ecosystem.
