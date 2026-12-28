use super::*;

#[test]
fn capped_canvas_can_change_fire_resolution_without_changing_buffer_size() {
    let dense = RenderSize::new(1200, 1000, 720.0);
    let expanded = RenderSize::new(1200, 1000, 840.0);
    assert_ne!(dense, expanded);
    assert_eq!(dense.fire_scale, 0.5);
    assert_eq!(expanded.fire_scale, 0.75);
    assert_eq!(expanded, RenderSize::new(1200, 1000, 900.0));
}

#[test]
fn hidden_egg_also_hides_its_yolk() {
    let mut yolk = Node {
        parent: Some(0),
        bt: Vec3::Y,
        br: Quat::IDENTITY,
        bs: Vec3::ONE,
        t: Vec3::Y,
        r: Quat::IDENTITY,
        s: Vec3::ONE,
        mesh: Some(1),
        world: Mat4::IDENTITY,
        smear: Vec3::ZERO,
    };
    let local = Mat4::from_translation(yolk.t);
    yolk.world = Mat4::from_scale(Vec3::ZERO) * local;
    assert_eq!(yolk.visible_mesh(), None);
    yolk.world = Mat4::from_rotation_x(1.5) * local;
    assert_eq!(yolk.visible_mesh(), yolk.mesh);
}

#[test]
fn returning_bacon_misses_the_current_toss_but_joins_the_next() {
    let mut bacon = Food::new(0, false);
    bacon.land_t = 16.52;
    assert!(bacon.toss_progress(16.55, 16.0) < 0.0);
    let next = bacon.toss_progress(18.4, 18.0);
    assert!((next - 0.5).abs() < 1e-5);
}

#[test]
fn startling_the_thief_preserves_the_pose_and_cancels_the_grab() {
    let mut raid = Raid::new(0, &Mat4::IDENTITY, 0.6, 0);
    raid.t = 6.0;
    let before = raid.figure();
    raid.startle();
    let after = raid.figure();
    assert!(after.head.abs_diff_eq(before.head, 1e-5));
    assert!(after.body.abs_diff_eq(before.body, 1e-5));
    for _ in 0..120 {
        raid.step(0.05);
        assert!(raid.rasher().is_none());
        assert!(raid.hand(Vec3::ZERO).is_none());
    }
    assert!(raid.over());
}

#[test]
fn kicked_stone_settles_on_the_ground_then_returns_to_its_socket() {
    for dir in [-1.0, 1.0] {
        let stone = hiker::Stone {
            node: 0,
            home: Vec3::new(2.0 * dir, -0.61, -1.5),
            rot: Quat::IDENTITY,
            shape: vec![-Vec3::Y * 0.15, Vec3::X * 0.2, Vec3::Y * 0.1],
        };
        let mut hike = Visit::new(stone, dir, 0);
        hike.t = hiker::KICK + 2.0;
        let (pos, rot) = hike.stone();
        let lowest = hike
            .stone
            .shape
            .iter()
            .map(|&v| (pos + rot * v).y)
            .fold(f32::MAX, f32::min);
        assert!((lowest - (guest::GROUND - 0.02)).abs() < 1e-5);
        hike.t = hiker::KICK + 11.0;
        assert_eq!(hike.stone(), (hike.stone.home, hike.stone.rot));
    }
}
