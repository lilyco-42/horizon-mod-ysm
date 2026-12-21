# Named YSM rotations on Blender avatars

Goal: reuse a loaded persona's named YTree clips without replacing the local mesh.
After /ysm_blender load, use /ysm_anims walk then /ysm_blender ysm tac:walk
(or a one-based number from the list). /ysm_blender auto resumes Blender states.

Design: reuse apply_slot at 24 Hz for up to 60 seconds. Select one rotation track
per recognized role, permute Y/Z, rotate about the target world-space pivot,
then compose parent-first. Retain one temporary looping clip (@ysm).
Requires parent-first Root, Body, Head, Left/Right Arm, ForeArm, Leg and
LowerLeg naming as in the V3 rig. No source translations, scale, IK,
rest-axis correction, facial animation or independent prop motion yet.

Horizon 26.3 local QA: tac:walk, sit, jump, sword_jump_attack and
slashblade:wave_edge_vertical rendered on the V3 mesh. Sit did not match
a seated pose accurately. This is not a universal compatibility claim.
