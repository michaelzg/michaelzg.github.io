use super::*;

#[test]
fn daylight_reverses_mid_fade_and_settles_at_either_end() {
    let mut light = light::Daylight::default();
    assert_eq!(light.amount(), 0.);
    light.select(true, false);
    light.step(0.3);
    let halfway = light.amount();
    assert!(halfway > 0. && halfway < 1.);
    light.select(false, false);
    assert_eq!(light.amount(), halfway);
    light.step(0.1);
    assert!(light.amount() < halfway);
    light.step(1.);
    assert_eq!(light.amount(), 0.);
    light.select(true, false);
    light.step(1.);
    assert_eq!(light.amount(), 1.);
}

#[test]
fn instant_daylight_applies_before_drawing_in_clear_weather_and_rain() {
    let mut light = light::Daylight::default();
    let clear = weather::Weather::new(false);
    let mut rain = weather::Weather::new(false);
    rain.mist = 1.;
    let clear_night = light.sky(&clear).horizon;
    let rainy_night = light.sky(&rain).horizon;
    light.select(true, true);
    assert_eq!(light.amount(), 1.);
    let rainy_day = light.sky(&rain).horizon;
    assert!(light.sky(&clear).horizon.cmpgt(rainy_day).all());
    assert!(rainy_day.cmpgt(rainy_night).all());
    light.select(false, true);
    assert_eq!(light.sky(&clear).horizon, clear_night);
    assert_eq!(light.sky(&rain).horizon, rainy_night);
}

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
fn opening_view_fits_the_stone_ring() {
    let scene = assets::load(include_bytes!("../../../models/campfire.bin")).unwrap();
    let eye =
        DEFAULT_TARGET + DEFAULT_RADIUS * Vec3::new(0.0, DEFAULT_PHI.cos(), DEFAULT_PHI.sin());
    let view = Mat4::look_at_rh(eye, DEFAULT_TARGET, Vec3::Y);
    let stones: Vec<_> = scene
        .nodes
        .iter()
        .filter(|n| n.name.starts_with("Stone"))
        .collect();
    assert_eq!(stones.len(), 11);
    for (w, h) in [(960., 540.), (640., 640.), (390., 844.), (320., 900.)] {
        let aspect = w / h;
        let proj = Mat4::perspective_rh_gl(camera_fov(aspect), aspect, NEAR_FAR.x, NEAR_FAR.y);
        for stone in &stones {
            let model = Mat4::from_scale_rotation_translation(stone.s, stone.r, stone.t);
            for prim in &scene.meshes[stone.mesh.unwrap()] {
                for &point in &prim.pos {
                    let p = model.transform_point3(point.into());
                    if p.y >= guest::GROUND {
                        let xy = (proj * view).project_point3(p).truncate();
                        assert!(
                            xy.abs().max_element() < 0.99,
                            "{w}×{h} {}: {xy:?}",
                            stone.name
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn bacon_tips_clear_the_top_edge_on_early_and_late_flips() {
    let home = DEFAULT_TARGET;
    let phi = DEFAULT_PHI;
    for (w, h) in [(800., 500.), (1280., 720.), (390., 844.)] {
        let aspect: f32 = w / h;
        let fov = camera_fov(aspect);
        let proj = Mat4::perspective_rh_gl(fov, aspect, NEAR_FAR.x, NEAR_FAR.y);
        for (duration, delay, flight) in [(1.5, 0.04, 0.50), (1.2, 0.24, 0.78)] {
            for step in 0..=100 {
                let u = step as f32 / 100.0;
                let progress = WINDUP + (delay + u * flight) / duration;
                let (target, radius) =
                    toss_framing(home, CLOSE_UP_RADIUS, fov, progress, 0.30 + 1.15);
                let eye = target + radius * Vec3::new(0.0, phi.cos(), phi.sin());
                let view = Mat4::look_at_rh(eye, target, Vec3::Y);
                // Back rasher at maximum rearward drift, tip pointing up throughout.
                let s = (progress - WINDUP) / (1.0 - WINDUP);
                let pan = 0.94 + 0.30 * (PI * s).sin() * (1.0 - 0.3 * s);
                let y = pan + 0.064 + 1.15 * 4.0 * u * (1.0 - u) + 0.52;
                let tip = Vec3::new(-0.15, y, -0.535 - 0.18);
                let screen = (proj * view).project_point3(tip);
                assert!(screen.y < 0.98, "{w}×{h}, {progress}: {screen:?}");
            }
        }
    }
}

#[test]
fn toss_framing_leaves_roomy_views_and_both_endpoints_alone() {
    let home = (DEFAULT_TARGET, CLOSE_UP_RADIUS);
    let frame = |degrees: f32, t| toss_framing(home.0, home.1, degrees.to_radians(), t, 1.45);
    assert_eq!(frame(32.0, 0.0), home);
    assert_eq!(frame(32.0, 1.0), home);
    assert_eq!(frame(64.0, 0.5), home);
}

#[test]
fn the_thief_enters_once_and_stays_gone_after_the_retreat() {
    let mut raid = Raid::new(0, &Mat4::IDENTITY, 0.6, 0);
    let mut last = raid.figure();
    assert_eq!(last.dim, 1.0);
    for frame in 1..=412 {
        raid.t = frame as f32 / 20.0;
        let pose = raid.figure();
        let movement = pose.body.w_axis.distance(last.body.w_axis);
        assert!(movement < 0.5, "jump at {}s", raid.t);
        match raid.t {
            t if t < 1.5 => assert!(pose.dim <= last.dim),
            t if t < 15.0 => assert_eq!(pose.dim, 0.0),
            t if t < 17.0 => assert!(pose.dim >= last.dim),
            _ => {
                assert_eq!(pose.dim, 1.0);
                assert!(pose.body.w_axis.x < -8.0);
            }
        }
        last = pose;
    }
}

#[test]
fn an_early_tap_sends_the_thief_straight_back_from_its_current_position() {
    for tap in [0.85, 1.25, 3.5, 4.0, 5.1] {
        let mut raid = Raid::new(0, &Mat4::IDENTITY, 0.6, 0);
        raid.t = tap;
        let start = raid.figure();
        let framing = raid.wide();
        let flames = raid.hush();
        assert!(raid.startle());
        assert!(raid.figure().head.abs_diff_eq(start.head, 1e-5));
        assert_eq!(raid.wide(), framing);
        assert_eq!(raid.hush(), flames);
        let mut last = start;
        for _ in 0..120 {
            raid.step(0.05);
            let pose = raid.figure();
            assert!(pose.body.w_axis.x < start.body.w_axis.x + 0.4);
            assert!(pose.dim >= last.dim);
            assert!(pose.head.w_axis.distance(last.head.w_axis) < 0.65);
            last = pose;
        }
        assert_eq!(last.dim, 1.0);
    }
}

#[test]
fn startling_the_thief_preserves_the_pose_and_cancels_the_grab() {
    let mut raid = Raid::new(0, &Mat4::IDENTITY, 0.6, 0);
    raid.t = 6.0;
    let before = raid.figure();
    assert!(raid.startle());
    assert!(!raid.startle());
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
fn toss_sounds_fire_once_even_when_a_frame_ends_on_the_beat() {
    let duration = 1.35;
    let launch = WINDUP * duration;
    let clunk = PAN_IMPACT * duration;
    assert_eq!(sound::pan(0.0, launch, duration), sound::LAUNCH);
    assert_eq!(sound::pan(launch, clunk, duration), sound::CLUNK);
    assert_eq!(sound::pan(clunk, duration, duration), 0);
    assert_eq!(
        sound::pan(0.0, duration, duration),
        sound::LAUNCH | sound::CLUNK
    );
}

#[test]
fn the_scorch_makes_one_sound_across_many_frames_of_sparks() {
    for dt in [0.05, 1.0 / 60.0] {
        let mut raid = Raid::new(0, &Mat4::IDENTITY, 0.6, 0);
        let (mut sparks, mut ignitions) = (0, 0);
        while !raid.over() {
            for cue in raid.step(dt) {
                if let Cue::Scorch { ignited, .. } = cue {
                    sparks += 1;
                    ignitions += u32::from(ignited);
                }
            }
        }
        assert!(sparks > 1);
        assert_eq!(ignitions, 1);
    }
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

#[test]
fn white_spreads_from_impact_and_yolk_settles_after_it() {
    let (start, child) = egg_landing(0.0);
    let mut prev = start;
    assert!(start.x < 0.5);
    let initial = start * child;
    for ms in 1..=650 {
        let (white, local) = egg_landing(ms as f32 / 1000.0);
        assert!(white.x >= prev.x && white.x <= 1.0);
        assert!(white.y <= prev.y);
        if ms <= 80 {
            assert!((white * local).abs_diff_eq(initial, 1e-5));
        }
        prev = white;
    }
    let (white, yolk) = egg_landing(0.55);
    assert_eq!(white, Vec3::ONE);
    assert!(yolk.y < 1.0);
    assert_eq!(egg_landing(0.65), (Vec3::ONE, Vec3::ONE));
}

#[test]
fn frying_follows_each_piece_from_contact_to_liftoff() {
    let mut piece = Food::new(0, true);
    assert_eq!(piece.contact(0.0, 0.0), 1.0);
    for state in [FState::Falling, FState::Taken, FState::Held, FState::Eaten] {
        piece.state = state;
        assert_eq!(piece.contact(1.0, 0.0), 0.0);
    }
    piece.state = FState::Pan;
    piece.land_t = 1.0;
    assert_eq!(piece.contact(1.0, 0.0), 0.0);
    assert!((piece.contact(1.07, 0.0) - 0.5).abs() < 1e-5);
    assert_eq!(piece.contact(1.2, 0.0), 1.0);
    assert_eq!(piece.contact(1.2, 0.1), 0.0);
}

#[test]
fn firefly_pulses_are_answered_in_the_same_rhythm_then_everything_fades() {
    let stone = Vec3::new(1.5, -0.36, 1.6);
    let mut v = firefly::Reply::new(&[stone], 0.0, 0, false);
    let mut calls = Vec::new();
    let mut replies = Vec::new();
    let (mut green, mut gold) = (false, false);
    for i in 200..1150 {
        v.t = i as f32 / 100.0;
        let (g, y) = (v.lantern(), v.ember());
        if g.w > 0.65 && !green {
            assert_eq!(g.truncate(), stone + Vec3::Y * 0.076);
            assert_eq!(v.insect(g.truncate()).1, 0.0);
            calls.push(i);
        }
        if y.w > 0.65 && !gold {
            let hand = v.hand(Vec3::ZERO).unwrap();
            assert_eq!(hand.grip, 1.0);
            assert!(y
                .truncate()
                .abs_diff_eq(hand.at + v.fingers().0 * 0.38, 1e-5));
            replies.push(i);
        }
        (green, gold) = (g.w > 0.65, y.w > 0.65);
    }
    assert_eq!((calls.len(), replies.len()), (2, 2));
    assert_eq!(calls[1] - calls[0], replies[1] - replies[0]);
    v.t = 13.2;
    let (g, y) = (v.lantern(), v.ember());
    assert!((0.25..0.43).contains(&g.truncate().distance(y.truncate())));
    assert!(g.w > 0.6 && y.w > 0.6 && v.echoes().next().is_none());
    v.t = 15.65;
    assert_eq!(v.mind().0, Mood::Tender);
    assert!(v.echoes().filter(|(l, _)| l.w > 0.1 && l.z < -1.0).count() >= 20);
    v.t = 18.0;
    assert!(v.over() && v.hand(Vec3::ZERO).is_none());
    assert_eq!(v.lantern().w + v.ember().w + v.wide(), 0.0);
    assert!(v.echoes().all(|(l, _)| l.w == 0.0));
}

#[test]
fn firefly_takes_eighteen_seconds_with_one_puff_and_two_quiet_sound_cues() {
    for dt in [0.05, 1.0 / 60.0] {
        let mut v = Guest::Firefly(firefly::Reply::new(&[Vec3::X], 0.0, 0, true));
        assert_eq!(v.kind(), 2);
        let mut sounds = Vec::new();
        while !v.over() && v.time() < 19.0 {
            assert_eq!(v.wide(), 0.0); // no camera movement in reduced motion
            for cue in v.step(dt) {
                sounds.push(match cue {
                    Cue::Breath => sound::BREATH,
                    Cue::Whisper => sound::WHISPER,
                    _ => panic!("unexpected cue"),
                });
            }
        }
        assert!((18.0..18.0 + dt + 0.001).contains(&v.time()));
        assert_eq!(sounds, [sound::BREATH, sound::WHISPER, sound::WHISPER]);
    }
}

#[test]
fn the_firefly_chooses_a_foreground_stone_clear_of_the_handle_after_orbiting() {
    let scene = assets::load(include_bytes!("../../../models/campfire.bin")).unwrap();
    let stones: Vec<_> = scene
        .nodes
        .iter()
        .filter(|n| n.name.starts_with("Stone"))
        .map(|n| n.t)
        .collect();
    for i in 0..36 {
        let theta = TAU * i as f32 / 36.0;
        let mut visit = firefly::Reply::new(&stones, theta, i, false);
        visit.t = 2.6;
        assert!(
            visit
                .lantern()
                .truncate()
                .dot(Quat::from_rotation_y(theta) * Vec3::Z)
                > 0.5
        );
        visit.t = 13.5;
        for light in [visit.lantern(), visit.ember()] {
            let p = light.truncate();
            assert!(p.distance(HANDLE * p.dot(HANDLE).max(0.0) + Vec3::Y * 0.94) > 0.45);
        }
    }
}
