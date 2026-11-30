mod blocks;
mod player;
mod render;
mod save;
mod world;

use std::path::Path;

use macroquad::prelude::*;

use blocks::{Block, PALETTE};
use player::Player;
use render::{Camera, Hud, Renderer};
use save::Edits;
use world::World;

const SLOTS: [KeyCode; 8] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
];

const FIELD_OF_VIEW: f32 = 66.0_f32.to_radians();

fn window() -> Conf {
    Conf {
        window_title: "Create!".into(),
        window_width: 960,
        window_height: 600,
        ..Default::default()
    }
}

fn movement() -> Vec2 {
    let pressed = |primary, alternate| f32::from(is_key_down(primary) || is_key_down(alternate));
    vec2(
        pressed(KeyCode::Right, KeyCode::D) - pressed(KeyCode::Left, KeyCode::A),
        pressed(KeyCode::Up, KeyCode::W) - pressed(KeyCode::Down, KeyCode::S),
    )
}

#[macroquad::main(window)]
async fn main() {
    let path = Path::new(save::PATH);
    let mut world = World::generate();
    let (mut edits, saves_enabled) = match Edits::read(path, &mut world) {
        Ok(edits) => (edits, true),
        Err(error) => {
            eprintln!("Could not open {}: {error}", path.display());
            (Edits::default(), false)
        }
    };
    let mut player = Player::new(world.spawn());
    let mut renderer = Renderer::new(&world);
    let mut hud = Hud::default();
    let mut selected = 0;
    let mut paused = true;
    let mut fullscreen = false;
    let mut retry_at = 0.0;
    let mut status_until = 0.0;
    let mut dirty = false;
    let mut save_failed = false;

    loop {
        let now = get_time();
        let was_paused = paused;
        if is_key_pressed(KeyCode::F11) {
            fullscreen = !fullscreen;
            set_fullscreen(fullscreen);
        }
        if is_key_pressed(KeyCode::Escape) {
            paused = true;
        } else if paused
            && (is_key_pressed(KeyCode::Enter) || is_mouse_button_pressed(MouseButton::Left))
        {
            paused = false;
        }
        if paused != was_paused {
            set_cursor_grab(!paused);
            show_mouse(paused);
        }

        let mut target = None;
        if !paused && !was_paused {
            if is_key_pressed(KeyCode::R) {
                player = Player::new(world.spawn());
            } else {
                let delta =
                    mouse_delta_position() * vec2(screen_width(), screen_height()) * 0.00115;
                player.look(delta);
            }
            player.walk(
                &world,
                movement(),
                is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
                is_key_pressed(KeyCode::Space),
                get_frame_time().min(0.08),
            );
            if let Some(slot) = SLOTS.iter().position(|&key| is_key_pressed(key)) {
                selected = slot;
            }
            let scroll = mouse_wheel().1;
            if scroll != 0.0 {
                selected = (selected as i32 - scroll.signum() as i32)
                    .rem_euclid(PALETTE.len() as i32) as usize;
            }

            target = player::cast(&world, player.eye(), player.direction(), 8.0);
            if let Some(hit) = &target {
                let remove =
                    is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::J);
                let place =
                    is_mouse_button_pressed(MouseButton::Right) || is_key_pressed(KeyCode::K);
                let edit = if remove && hit.block.y > 0 {
                    Some((hit.block, Block::Air))
                } else if place
                    && World::contains(hit.adjacent)
                    && world.get(hit.adjacent) == Block::Air
                    && !player.occupies(hit.adjacent)
                {
                    Some((hit.adjacent, PALETTE[selected]))
                } else {
                    None
                };
                if let Some((cell, block)) = edit {
                    world.set(cell, block);
                    renderer.update(&world, cell);
                    edits.record(cell, block);
                    dirty = true;
                    target = player::cast(&world, player.eye(), player.direction(), 8.0);
                }
            }
        }
        if saves_enabled && dirty && now >= retry_at {
            match edits.write(path) {
                Ok(()) => {
                    dirty = false;
                    save_failed = false;
                    status_until = now + 1.4;
                }
                Err(error) => {
                    retry_at = now + 2.0;
                    save_failed = true;
                    eprintln!("Could not save {}: {error}", path.display());
                }
            }
        }
        let notice = if !saves_enabled {
            "Save could not be opened. Changes are temporary."
        } else if save_failed {
            "Save failed. Retrying..."
        } else if now < status_until {
            "World saved"
        } else {
            ""
        };

        let camera = Camera {
            eye: player.eye(),
            forward: player.direction(),
            fov: FIELD_OF_VIEW,
            near: 0.04,
            far: 185.0,
        };
        renderer.draw(&camera, now as f32);
        if let Some(hit) = target {
            set_camera(&camera.overlay());
            draw_cube_wires(
                hit.block.as_vec3() + Vec3::splat(0.5),
                Vec3::splat(1.006),
                Color::new(0.08, 0.1, 0.09, 1.0),
            );
        }
        set_default_camera();
        hud.draw(renderer.atlas(), selected, paused, notice);
        next_frame().await;
    }
}
