# Create! progress

## 2026-11-30

- Built Create! as an original Rust voxel sandbox using Macroquad. The game loop, materials, terrain generation, player movement and targeting, rendering, and save handling each have their own source file.
- Added a finite generated world with tree canopies, eight building materials, arrow-key movement, mouse look, jumping, sprinting, block placement and removal, and automatic saves.
- Opened the initial build in a visible window. The preview exposed a perspective projection error. Corrected the camera field of view to use radians. Computer Use was stopped before the corrected window, hands-on building, and restart behavior could be verified visually.
- Verified formatting, strict Clippy, and both automated tests covering block targeting and save/load for placements and removals. Built the corrected release executable under `target/verified/release/create.exe` because the initial preview still held the default executable open.
- Screenshot of the initial preview before the correction is at `screenshots/2026-11-30_20-54-21_initial-preview-projection-issue.png`.
- Replaced the renderer with a render engine in `src/render.rs`. Chunk meshes now live in static GPU buffers and are re-uploaded only when an edit affects them. Custom shaders add sun and sky lighting, per-vertex ambient occlusion, soft voxel shadows traced toward the sun (leaves let some light through), swaying leaves, a sky dome with a sun and drifting clouds, filmic tone mapping, and fog that matches the sky.
- Regenerated block textures at 32 px with more detailed patterns. Distant surfaces settle toward each tile's average colour to avoid shimmering.
- Redesigned the hotbar: bevelled slots, isometric 3D block icons, a chunky selection frame, and a block name that fades after switching.
- Verified formatting, strict Clippy and nine automated tests (camera projection, face winding, ambient occlusion, sun shadows, shadow rebuild range, atlas, targeting, movement, saves). The release build was launched and inspected on screen: sky, clouds, lighting, occlusion, shadows and the new hotbar render correctly. A tuning pass then moved the sun to the side, lowered exposure, and calmed the grass and leaf textures.
