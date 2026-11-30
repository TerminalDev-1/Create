# Create!

Create! is a single-player voxel sandbox written in Rust. Explore an original, generated landscape and build with eight materials.

Run from the project folder with Rust and Cargo installed.

```powershell
cargo run --release
```

| Control | Action |
| --- | --- |
| Enter or click | Start or resume |
| WASD or arrow keys | Move |
| Mouse | Look around |
| Space | Jump |
| Shift | Sprint |
| Left click or J | Remove a block |
| Right click or K | Place a block |
| 1–8 or scroll wheel | Select a material from the bottom hotbar |
| R | Return to the starting lookout |
| Esc | Pause and view controls |
| F11 | Toggle fullscreen |

The world is 96 × 40 × 96 blocks. Changes are saved automatically to `saves/meadow.txt` relative to the folder you launch from.

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Game loop and input |
| `src/blocks.rs` | Materials and generated textures |
| `src/world.rs` | Terrain generation and block storage |
| `src/player.rs` | Movement, collision, and block targeting |
| `src/render.rs` | Render engine: GPU chunk buffers, camera, sky and terrain passes |
| `src/render/mesh.rs` | Chunk meshing with ambient occlusion, sun shadows and leaf sway |
| `src/render/hud.rs` | Hotbar with 3D block icons, crosshair, notices and pause panel |
| `src/render/shaders/` | Custom GLSL: terrain lighting and fog, sky with sun and clouds |
| `src/save.rs` | Saving and loading world edits |
