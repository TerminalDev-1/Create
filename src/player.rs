use macroquad::prelude::*;

use crate::world::World;

const RADIUS: f32 = 0.28;
const BODY: f32 = 1.76;
const EYE: f32 = 1.57;

pub struct Player {
    feet: Vec3,
    yaw: f32,
    pitch: f32,
    falling: f32,
}

impl Player {
    pub fn new(feet: Vec3) -> Self {
        Self {
            feet,
            yaw: -0.12,
            pitch: -0.28,
            falling: 0.0,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.feet + Vec3::Y * EYE
    }

    pub fn direction(&self) -> Vec3 {
        vec3(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
    }

    pub fn look(&mut self, delta: Vec2) {
        self.yaw = (self.yaw - delta.x).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + delta.y).clamp(-1.54, 1.54);
    }

    pub fn walk(&mut self, world: &World, input: Vec2, sprint: bool, jump: bool, dt: f32) {
        let forward = vec3(self.yaw.sin(), 0.0, -self.yaw.cos());
        let right = forward.cross(Vec3::Y);
        let speed = if sprint { 7.0 } else { 4.5 };
        let input = input.clamp_length_max(1.0);
        let travel = (forward * input.y + right * input.x) * speed * dt;
        if jump && self.falling <= 0.0 && collides(world, self.feet - Vec3::Y * 0.06) {
            self.falling = 7.1;
        }
        let steps = (dt * 120.0).ceil().max(1.0) as u32;
        for _ in 0..steps {
            self.slide(world, vec3(travel.x / steps as f32, 0.0, 0.0));
            self.slide(world, vec3(0.0, 0.0, travel.z / steps as f32));
            let step = dt / steps as f32;
            self.falling = (self.falling - 20.0 * step).max(-24.0);
            if !self.slide(world, vec3(0.0, self.falling * step, 0.0)) {
                self.falling = 0.0;
            }
        }
    }

    fn slide(&mut self, world: &World, delta: Vec3) -> bool {
        if collides(world, self.feet + delta) {
            return false;
        }
        self.feet += delta;
        true
    }

    pub fn occupies(&self, cell: IVec3) -> bool {
        let (min, max) = bounds(self.feet);
        cell.cmpge(min).all() && cell.cmple(max).all()
    }
}

fn bounds(feet: Vec3) -> (IVec3, IVec3) {
    let min = feet - vec3(RADIUS, 0.0, RADIUS);
    let max = feet + vec3(RADIUS, BODY, RADIUS) - Vec3::splat(0.0001);
    (min.floor().as_ivec3(), max.floor().as_ivec3())
}

fn collides(world: &World, feet: Vec3) -> bool {
    let (min, max) = bounds(feet);
    for y in min.y..=max.y {
        for z in min.z..=max.z {
            for x in min.x..=max.x {
                if world.solid(ivec3(x, y, z)) {
                    return true;
                }
            }
        }
    }
    false
}

pub struct Hit {
    pub block: IVec3,
    pub adjacent: IVec3,
}

pub fn cast(world: &World, origin: Vec3, direction: Vec3, reach: f32) -> Option<Hit> {
    let mut cell = origin.floor().as_ivec3();
    let mut crossing = Vec3::splat(f32::INFINITY);
    let mut spacing = crossing;
    let mut step = IVec3::ZERO;
    for axis in 0..3 {
        let component = direction[axis];
        if component.abs() > f32::EPSILON {
            step[axis] = if component > 0.0 { 1 } else { -1 };
            let boundary = cell[axis] + i32::from(component > 0.0);
            crossing[axis] = (boundary as f32 - origin[axis]) / component;
            spacing[axis] = component.abs().recip();
        }
    }
    loop {
        let axis = if crossing.x <= crossing.y && crossing.x <= crossing.z {
            0
        } else if crossing.y <= crossing.z {
            1
        } else {
            2
        };
        if crossing[axis] > reach {
            return None;
        }
        let adjacent = cell;
        cell[axis] += step[axis];
        crossing[axis] += spacing[axis];
        if world.solid(cell) {
            return World::contains(cell).then_some(Hit {
                block: cell,
                adjacent,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::Block;

    #[test]
    fn the_lookout_allows_immediate_building_movement_and_jumping() {
        let world = World::generate();
        let spawn = world.spawn();
        let mut player = Player::new(spawn);
        let hit = cast(&world, player.eye(), player.direction(), 8.0).unwrap();
        assert_eq!(world.get(hit.adjacent), Block::Air);
        assert!(!player.occupies(hit.adjacent));

        for _ in 0..30 {
            player.walk(&world, Vec2::Y, false, false, 1.0 / 60.0);
        }
        assert!(player.feet.z < spawn.z - 2.0);
        let ground = player.feet.y;
        for frame in 0..18 {
            player.walk(&world, Vec2::ZERO, false, frame == 0, 1.0 / 60.0);
        }
        assert!(player.feet.y > ground + 1.0);
        assert!(!collides(&world, player.feet));
    }

    #[test]
    fn ray_returns_the_entered_face_and_respects_reach() {
        let mut world = World::generate();
        world.set(ivec3(20, 35, 20), Block::Slate);
        let start = vec3(18.5, 35.5, 20.5);
        assert!(cast(&world, start, Vec3::X, 1.4).is_none());
        let hit = cast(&world, start, Vec3::X, 1.6).unwrap();
        assert_eq!(hit.block, ivec3(20, 35, 20));
        assert_eq!(hit.adjacent, ivec3(19, 35, 20));
    }
}
