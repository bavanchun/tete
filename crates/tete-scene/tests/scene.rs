//! The scene as the app uses it.

use tete_scene::{Scene, View, ball, digits};
use tete_ui::{Canvas, Motion};

const COLUMNS: i32 = 120;
const ROWS: i32 = 16;

fn load() -> Vec<f32> {
    (0..200).map(|i| (i * 37 % 100) as f32).collect()
}

fn view(cpu: &[f32]) -> View<'_> {
    View {
        top: 0,
        rows: ROWS,
        score: Some(80),
        checked: 1.0,
        cpu,
        sample_age: 0.0,
        memory: 0.6,
        lively: true,
        visible: true,
    }
}

struct Player {
    canvas: Canvas,
    motion: Motion,
    scene: Scene,
}

impl Player {
    fn new(columns: i32, rows: i32, calm: bool) -> Self {
        Self { canvas: Canvas::new(columns, rows), motion: Motion::new(calm), scene: Scene::default() }
    }

    fn draw(&mut self, now: f64, view: &View<'_>) {
        self.motion.begin(now);
        self.scene.draw(&mut self.canvas, &mut self.motion, view);
    }

    fn picture(&self) -> Vec<Option<[tete_ui::Rgb; 8]>> {
        let (w, h) = (self.canvas.width(), self.canvas.height());
        (0..w * h).map(|i| self.canvas.tile(i % w, i / w).copied()).collect()
    }
}

#[test]
fn any_size_and_any_value_is_fine() {
    let extreme = [f32::NAN, -5.0, 1e9, 30.0];
    for (columns, rows) in [(0, 0), (1, 1), (0, 9), (9, 0), (2, 1), (3, 40), (120, 3), (80, 10), (400, 90)] {
        for scene_rows in [-1, 0, 1, rows, i32::MAX] {
            for (score, memory) in [(None, -3.0), (Some(0), 0.0), (Some(100), 1.0), (Some(255), f32::NAN)] {
                let mut player = Player::new(columns, rows, false);
                for now in [0.0, 0.5, 3.0, 9.0, 1e7] {
                    for top in [0, -2, 5] {
                        let view =
                            View { top, rows: scene_rows, score, memory, checked: memory, ..view(&extreme) };
                        player.draw(now, &view);
                    }
                }
            }
        }
    }
}

#[test]
fn large_shapes_are_clipped() {
    for (columns, rows) in [(0, 0), (1, 1), (3, 2), (200, 50)] {
        let mut canvas = Canvas::new(columns, rows);
        for at in [-500, -9, -1, 0, 1, 500] {
            digits(&mut canvas, at, at, "0123456789 x");
            ball(&mut canvas, at as f32, at, at as f32 / 7.0);
        }
    }
}

#[test]
fn the_shown_score_follows_when_the_moon_has_finished() {
    let cpu = load();
    let mut player = Player::new(COLUMNS, ROWS, false);
    let at = |player: &mut Player, now, score, visible| {
        player.draw(now, &View { score, visible, ..view(&cpu) });
        player.scene.shown_score()
    };
    assert_eq!(at(&mut player, 0.0, None, true), None);
    assert_eq!(at(&mut player, 1.0, Some(60), true), Some(60));
    assert_eq!(at(&mut player, 3.0, Some(60), true), Some(60));
    assert_eq!(at(&mut player, 4.0, Some(90), false), Some(60), "nobody is looking");
    assert_eq!(at(&mut player, 5.0, Some(90), true), Some(60));
    assert_eq!(at(&mut player, 5.5, Some(90), true), Some(60));
    assert_eq!(at(&mut player, 6.2, Some(90), true), Some(90));
}

#[test]
fn nothing_is_booked_when_the_scene_is_still() {
    let cpu = load();
    let mut player = Player::new(COLUMNS, ROWS, false);
    for score in [None, Some(40), Some(100)] {
        let still = View { score, lively: false, ..view(&cpu) };
        let start = f64::from(score.unwrap_or(0));
        player.draw(start, &still);
        player.draw(start + 5.0, &still);
        assert_eq!(player.motion.wake(), None, "{score:?}");
        let before = player.picture();
        player.draw(start + 9.0, &still);
        assert!(player.picture() == before, "{score:?}");
    }

    let mut calm = Player::new(COLUMNS, ROWS, true);
    for (now, score) in [(0.0, None), (1.0, Some(40)), (2.0, Some(100)), (2.1, Some(100))] {
        calm.draw(now, &View { score, memory: 0.3 + now as f32 / 10.0, ..view(&cpu) });
        assert_eq!((calm.motion.wake(), calm.scene.shown_score()), (None, score));
    }
}

#[test]
fn an_unknown_share_does_not_book_frames_forever() {
    let mut player = Player::new(COLUMNS, ROWS, false);
    for now in [0.0, 5.0, 10.0] {
        player.draw(
            now,
            &View { score: None, checked: f32::NAN, memory: f32::NAN, lively: false, ..view(&[]) },
        );
    }
    assert_eq!(player.motion.wake(), None);
}

#[test]
fn a_quiet_scene_books_few_frames() {
    let cpu = load();
    let mut player = Player::new(COLUMNS, ROWS, false);
    let (mut now, mut frames) = (0.0, 0);
    player.draw(now, &view(&cpu));
    while now < 12.0 {
        now = player.motion.wake().unwrap();
        player.draw(now, &View { sample_age: now % 0.5, ..view(&cpu) });
        frames += i32::from(now > 2.0);
    }
    assert!(frames <= 10 * 12, "{frames} frames in 10 seconds");
}

#[test]
fn it_stops_moving_without_a_jump() {
    let cpu = load();
    let mut player = Player::new(COLUMNS, ROWS, false);
    let mut now = 0.0;
    while now < 3.0 {
        player.draw(now, &View { score: Some(100), ..view(&cpu) });
        now += 0.05;
    }
    let walking = player.picture();
    player.draw(now, &View { score: Some(100), lively: false, ..view(&cpu) });
    assert!(player.picture() == walking);
}

#[test]
fn the_same_inputs_give_the_same_picture() {
    let cpu = load();
    let mut players = [(); 2].map(|()| Player::new(COLUMNS, ROWS, false));
    for i in 0..200 {
        let score = if i < 40 { None } else { Some(100) };
        let view =
            View { score, checked: i as f32 / 40.0, sample_age: f64::from(i % 10) * 0.05, ..view(&cpu) };
        for player in &mut players {
            player.draw(f64::from(i) * 0.05, &view);
        }
        assert!(players[0].picture() == players[1].picture(), "frame {i}");
    }
}
