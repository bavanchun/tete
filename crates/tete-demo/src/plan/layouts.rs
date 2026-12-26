//! Invented buildings, one for each of the drawings. All of them share the same
//! frame: axes from 80 to 530 across and from 70 to 300 down.

use super::layout::Dir::{Down, Left, Right, Up};
use super::layout::{Item, Layout, door};

use Item::{Basin, Bed, Desk, Kitchen, Sofa, Table, Toilet};

const OUTLINE: [[f32; 4]; 4] = [
    [80.0, 70.0, 530.0, 70.0],
    [530.0, 70.0, 530.0, 300.0],
    [80.0, 300.0, 530.0, 300.0],
    [80.0, 70.0, 80.0, 300.0],
];

/// One floor of a narrow house.
pub fn townhouse() -> Layout {
    Layout {
        xs: vec![80.0, 200.0, 320.0, 420.0, 530.0],
        ys: vec![70.0, 180.0, 300.0],
        walls: OUTLINE.into(),
        partitions: vec![
            [200.0, 70.0, 200.0, 180.0],
            [80.0, 180.0, 320.0, 180.0],
            [320.0, 70.0, 320.0, 300.0],
            [420.0, 70.0, 420.0, 180.0],
            [420.0, 180.0, 530.0, 180.0],
        ],
        doors: vec![
            door(150.0, 180.0, Right, Up, 34.0),
            door(272.0, 180.0, Right, Up, 32.0),
            door(420.0, 150.0, Up, Right, 30.0),
            door(320.0, 200.0, Down, Left, 38.0),
            door(346.0, 300.0, Right, Up, 44.0),
        ],
        windows: vec![
            (140.0, 70.0),
            (260.0, 70.0),
            (475.0, 70.0),
            (140.0, 300.0),
            (250.0, 300.0),
            (475.0, 300.0),
            (80.0, 125.0),
            (80.0, 240.0),
            (530.0, 125.0),
            (530.0, 240.0),
        ],
        stairs: vec![[334.0, 80.0, 406.0, 170.0]],
        tiled: vec![[424.0, 74.0, 526.0, 176.0]],
        furniture: vec![
            Bed { at: [86.0, 92.0, 150.0, 144.0], head: Left },
            Bed { at: [218.0, 76.0, 270.0, 140.0], head: Up },
            Desk { at: [294.0, 90.0, 314.0, 128.0], chair: Left },
            Sofa { at: [86.0, 202.0, 114.0, 280.0], back: Left },
            Table { at: [132.0, 224.0, 154.0, 258.0], chairs: false },
            Table { at: [232.0, 214.0, 268.0, 266.0], chairs: true },
            Toilet { wall: (492.0, 74.0), tank: Up },
            Basin { at: (448.0, 84.0) },
            Basin { at: (512.0, 162.0) },
            Kitchen { at: [500.0, 188.0, 524.0, 292.0] },
            Table { at: [426.0, 212.0, 462.0, 252.0], chairs: true },
        ],
        ..Layout::default()
    }
}

/// The beams and slabs that carry a floor.
pub fn framing() -> Layout {
    let xs = [80.0, 200.0, 330.0, 450.0, 530.0];
    let ys = [70.0, 150.0, 220.0, 300.0];
    let main_level = ys.map(|y| ([80.0, y, 530.0, y], 4.0));
    let main_upright = xs.map(|x| ([x, 70.0, x, 300.0], 4.0));
    let secondary = [140.0, 265.0, 390.0].map(|x| ([x, 70.0, x, 300.0], 2.5));
    Layout {
        xs: xs.into(),
        ys: ys.into(),
        beams: [main_level.as_slice(), &main_upright, &secondary].concat(),
        stairs: vec![[458.0, 80.0, 522.0, 140.0]],
        shafts: vec![[470.0, 240.0, 512.0, 282.0]],
        hatched: vec![[88.0, 228.0, 133.0, 292.0]],
        labels: vec![
            ((110.0, 110.0), "S1"),
            ((170.0, 110.0), "S1"),
            ((232.0, 110.0), "S2"),
            ((297.0, 110.0), "S2"),
            ((360.0, 110.0), "S1"),
            ((420.0, 110.0), "S1"),
            ((110.0, 185.0), "S3"),
            ((170.0, 185.0), "S3"),
            ((232.0, 185.0), "S2"),
            ((297.0, 185.0), "S2"),
            ((360.0, 185.0), "S3"),
            ((420.0, 185.0), "S3"),
            ((490.0, 185.0), "S3"),
            ((170.0, 260.0), "S1"),
            ((232.0, 260.0), "S2"),
            ((297.0, 260.0), "S2"),
            ((360.0, 260.0), "S1"),
            ((420.0, 260.0), "S1"),
        ],
        ..Layout::default()
    }
}

/// Footings M1 to M4 and the beams that tie them.
pub fn footings() -> Layout {
    let xs = [90.0, 230.0, 370.0, 510.0];
    let ys = [80.0, 190.0, 300.0];
    let level = ys.map(|y| ([90.0, y, 510.0, y], 3.5));
    let upright = xs.map(|x| ([x, 80.0, x, 300.0], 3.5));
    // Each with its half width and half height.
    let pads: [(f32, f32, f32, f32, &str); 12] = [
        (90.0, 80.0, 21.0, 21.0, "M1"),
        (230.0, 80.0, 28.0, 22.0, "M2"),
        (370.0, 80.0, 28.0, 22.0, "M2"),
        (510.0, 80.0, 21.0, 21.0, "M1"),
        (90.0, 190.0, 22.0, 28.0, "M2"),
        (230.0, 190.0, 34.0, 34.0, "M3"),
        (370.0, 190.0, 34.0, 34.0, "M3"),
        (510.0, 190.0, 24.0, 38.0, "M4"),
        (90.0, 300.0, 21.0, 21.0, "M1"),
        (230.0, 300.0, 28.0, 22.0, "M2"),
        (370.0, 300.0, 28.0, 22.0, "M2"),
        (510.0, 300.0, 21.0, 21.0, "M1"),
    ];
    Layout {
        xs: xs.into(),
        ys: ys.into(),
        beams: [level.as_slice(), &upright].concat(),
        footings: pads.iter().map(|&(x, y, w, h, _)| [x - w, y - h, x + w, y + h]).collect(),
        // Above the footing, inwards from its column, so the dimensions stay clear.
        labels: pads
            .iter()
            .map(|&(x, y, w, h, name)| {
                let side = if x > 400.0 { -1.0 } else { 1.0 };
                ((x + side * (w + 12.0), y - h + 2.0), name)
            })
            .collect(),
        ..Layout::default()
    }
}

/// A floor of flats along a corridor, with the stair and the lift at one end.
pub fn apartments() -> Layout {
    Layout {
        xs: vec![80.0, 190.0, 300.0, 420.0, 530.0],
        ys: vec![70.0, 170.0, 210.0, 300.0],
        walls: OUTLINE.into(),
        partitions: vec![
            [80.0, 170.0, 530.0, 170.0],
            [80.0, 210.0, 420.0, 210.0],
            [300.0, 70.0, 300.0, 170.0],
            [300.0, 210.0, 300.0, 300.0],
            [420.0, 210.0, 420.0, 300.0],
            [190.0, 70.0, 190.0, 170.0],
            [420.0, 70.0, 420.0, 170.0],
            [190.0, 210.0, 190.0, 300.0],
            [246.0, 120.0, 246.0, 170.0],
            [354.0, 120.0, 354.0, 170.0],
            [246.0, 120.0, 354.0, 120.0],
            [246.0, 210.0, 246.0, 256.0],
            [354.0, 210.0, 354.0, 256.0],
            [246.0, 256.0, 354.0, 256.0],
            [478.0, 210.0, 478.0, 300.0],
        ],
        doors: vec![
            door(140.0, 170.0, Right, Up, 32.0),
            door(190.0, 98.0, Down, Right, 30.0),
            door(254.0, 120.0, Right, Down, 24.0),
            door(470.0, 170.0, Left, Up, 32.0),
            door(420.0, 98.0, Down, Left, 30.0),
            door(346.0, 120.0, Left, Down, 24.0),
            door(140.0, 210.0, Right, Down, 32.0),
            door(190.0, 258.0, Down, Right, 28.0),
            door(246.0, 216.0, Down, Right, 24.0),
            door(368.0, 210.0, Right, Down, 34.0),
            door(354.0, 216.0, Down, Left, 24.0),
        ],
        windows: vec![
            (135.0, 70.0),
            (245.0, 70.0),
            (355.0, 70.0),
            (475.0, 70.0),
            (135.0, 300.0),
            (245.0, 300.0),
            (360.0, 300.0),
            (80.0, 120.0),
            (80.0, 190.0),
            (80.0, 255.0),
            (530.0, 120.0),
            (530.0, 190.0),
        ],
        stairs: vec![[428.0, 220.0, 470.0, 292.0]],
        shafts: vec![[486.0, 236.0, 522.0, 276.0]],
        tiled: vec![
            [250.0, 124.0, 296.0, 166.0],
            [304.0, 124.0, 350.0, 166.0],
            [250.0, 214.0, 296.0, 252.0],
            [304.0, 214.0, 350.0, 252.0],
        ],
        furniture: vec![
            Sofa { at: [86.0, 86.0, 110.0, 146.0], back: Left },
            Table { at: [126.0, 102.0, 142.0, 132.0], chairs: false },
            Kitchen { at: [146.0, 74.0, 186.0, 94.0] },
            Bed { at: [232.0, 76.0, 296.0, 113.0], head: Right },
            Bed { at: [304.0, 76.0, 368.0, 113.0], head: Left },
            Sofa { at: [500.0, 86.0, 524.0, 146.0], back: Right },
            Table { at: [468.0, 102.0, 484.0, 132.0], chairs: false },
            Kitchen { at: [424.0, 74.0, 464.0, 94.0] },
            Toilet { wall: (284.0, 166.0), tank: Down },
            Basin { at: (260.0, 156.0) },
            Toilet { wall: (316.0, 166.0), tank: Down },
            Basin { at: (340.0, 156.0) },
            Sofa { at: [86.0, 228.0, 110.0, 284.0], back: Left },
            Table { at: [126.0, 244.0, 142.0, 274.0], chairs: false },
            Kitchen { at: [146.0, 276.0, 186.0, 296.0] },
            Bed { at: [232.0, 260.0, 296.0, 296.0], head: Right },
            Toilet { wall: (296.0, 232.0), tank: Right },
            Basin { at: (262.0, 244.0) },
            Bed { at: [304.0, 260.0, 368.0, 296.0], head: Left },
            Kitchen { at: [396.0, 250.0, 416.0, 296.0] },
            Toilet { wall: (304.0, 232.0), tank: Left },
            Basin { at: (338.0, 244.0) },
        ],
        ..Layout::default()
    }
}

/// A house with a wide living room that opens onto a terrace.
pub fn villa() -> Layout {
    Layout {
        xs: vec![80.0, 190.0, 330.0, 430.0, 530.0],
        ys: vec![70.0, 160.0, 230.0, 300.0],
        walls: vec![
            [80.0, 70.0, 530.0, 70.0],
            [80.0, 70.0, 80.0, 300.0],
            [530.0, 70.0, 530.0, 300.0],
            [80.0, 300.0, 190.0, 300.0],
            [430.0, 300.0, 530.0, 300.0],
            [190.0, 230.0, 430.0, 230.0],
            [190.0, 230.0, 190.0, 300.0],
            [430.0, 230.0, 430.0, 300.0],
        ],
        partitions: vec![
            [190.0, 70.0, 190.0, 230.0],
            [80.0, 180.0, 190.0, 180.0],
            [430.0, 70.0, 430.0, 160.0],
            [430.0, 160.0, 530.0, 160.0],
        ],
        doors: vec![
            door(190.0, 122.0, Down, Left, 32.0),
            door(190.0, 190.0, Down, Left, 32.0),
            door(430.0, 112.0, Down, Right, 28.0),
            door(268.0, 230.0, Right, Up, 44.0),
        ],
        windows: vec![
            (135.0, 70.0),
            (260.0, 70.0),
            (480.0, 70.0),
            (135.0, 300.0),
            (480.0, 300.0),
            (80.0, 125.0),
            (80.0, 250.0),
            (530.0, 115.0),
            (530.0, 230.0),
            (228.0, 230.0),
            (372.0, 230.0),
        ],
        stairs: vec![[336.0, 80.0, 422.0, 124.0]],
        tiled: vec![[434.0, 74.0, 526.0, 156.0], [196.0, 236.0, 424.0, 296.0]],
        railings: vec![[190.0, 300.0, 430.0, 300.0]],
        furniture: vec![
            Bed { at: [86.0, 92.0, 150.0, 146.0], head: Left },
            Bed { at: [86.0, 214.0, 150.0, 266.0], head: Left },
            Desk { at: [142.0, 276.0, 178.0, 294.0], chair: Up },
            Sofa { at: [220.0, 76.0, 300.0, 104.0], back: Up },
            Table { at: [238.0, 118.0, 284.0, 138.0], chairs: false },
            Table { at: [342.0, 164.0, 394.0, 196.0], chairs: true },
            Toilet { wall: (526.0, 96.0), tank: Right },
            Basin { at: (506.0, 144.0) },
            Kitchen { at: [500.0, 172.0, 524.0, 292.0] },
            Table { at: [282.0, 252.0, 332.0, 280.0], chairs: true },
        ],
        ..Layout::default()
    }
}

/// Small offices over an open work floor, with many doors and a railing.
pub fn offices() -> Layout {
    let rooms = [80.0, 170.0, 260.0, 350.0, 440.0];
    let desks = [96.0, 148.0, 200.0, 364.0];
    Layout {
        xs: vec![80.0, 170.0, 260.0, 350.0, 440.0, 530.0],
        ys: vec![70.0, 170.0, 230.0, 300.0],
        walls: OUTLINE.into(),
        partitions: vec![
            [80.0, 170.0, 530.0, 170.0],
            [170.0, 70.0, 170.0, 170.0],
            [260.0, 70.0, 260.0, 170.0],
            [350.0, 70.0, 350.0, 170.0],
            [440.0, 70.0, 440.0, 170.0],
            [440.0, 230.0, 440.0, 300.0],
        ],
        doors: vec![
            door(108.0, 170.0, Right, Up, 30.0),
            door(232.0, 170.0, Left, Up, 30.0),
            door(288.0, 170.0, Right, Up, 30.0),
            door(412.0, 170.0, Left, Up, 30.0),
            door(468.0, 170.0, Right, Up, 30.0),
            door(276.0, 300.0, Right, Up, 29.0),
            door(334.0, 300.0, Left, Up, 29.0),
        ],
        windows: rooms
            .iter()
            .map(|x| (x + 45.0, 70.0))
            .chain([(125.0, 300.0), (215.0, 300.0), (395.0, 300.0)])
            .chain([(80.0, 120.0), (80.0, 200.0), (80.0, 265.0), (530.0, 120.0), (530.0, 200.0)])
            .collect(),
        stairs: vec![[448.0, 242.0, 520.0, 290.0]],
        railings: vec![[440.0, 230.0, 530.0, 230.0]],
        furniture: rooms
            .iter()
            .map(|x| Desk { at: [x + 22.0, 92.0, x + 68.0, 114.0], chair: Up })
            .chain(desks.map(|x| Desk { at: [x, 252.0, x + 40.0, 270.0], chair: Up }))
            .collect(),
        ..Layout::default()
    }
}

/// Two classrooms, the washrooms and an open corridor.
pub fn school() -> Layout {
    let classrooms = [80.0, 230.0];
    let pupils = classrooms.iter().flat_map(|x| {
        [110.0, 148.0, 186.0].into_iter().flat_map(move |y| {
            [18.0, 62.0, 106.0].map(|dx| Desk { at: [x + dx, y, x + dx + 28.0, y + 13.0], chair: Down })
        })
    });
    let teachers = classrooms.map(|x| Desk { at: [x + 52.0, 86.0, x + 100.0, 98.0], chair: Up });
    let washrooms =
        [(398.0, 74.0), (430.0, 74.0), (480.0, 74.0), (512.0, 74.0)].map(|wall| Toilet { wall, tank: Up });
    Layout {
        xs: vec![80.0, 230.0, 380.0, 455.0, 530.0],
        ys: vec![70.0, 230.0, 300.0],
        walls: vec![
            [80.0, 70.0, 530.0, 70.0],
            [80.0, 70.0, 80.0, 230.0],
            [80.0, 230.0, 530.0, 230.0],
            [530.0, 70.0, 530.0, 300.0],
        ],
        partitions: vec![
            [230.0, 70.0, 230.0, 230.0],
            [380.0, 70.0, 380.0, 230.0],
            [380.0, 150.0, 530.0, 150.0],
            [455.0, 70.0, 455.0, 150.0],
        ],
        doors: vec![
            door(96.0, 230.0, Right, Up, 32.0),
            door(214.0, 230.0, Left, Up, 32.0),
            door(246.0, 230.0, Right, Up, 32.0),
            door(364.0, 230.0, Left, Up, 32.0),
            door(396.0, 150.0, Right, Up, 28.0),
            door(468.0, 150.0, Right, Up, 28.0),
            door(486.0, 230.0, Right, Up, 34.0),
        ],
        windows: vec![
            (118.0, 70.0),
            (192.0, 70.0),
            (268.0, 70.0),
            (342.0, 70.0),
            (418.0, 70.0),
            (492.0, 70.0),
            (155.0, 230.0),
            (305.0, 230.0),
            (80.0, 150.0),
            (530.0, 110.0),
            (530.0, 190.0),
        ],
        stairs: vec![[392.0, 164.0, 468.0, 220.0]],
        tiled: vec![[384.0, 74.0, 451.0, 146.0], [459.0, 74.0, 526.0, 146.0]],
        railings: vec![[80.0, 230.0, 80.0, 300.0], [80.0, 300.0, 530.0, 300.0]],
        furniture: pupils
            .chain(teachers)
            .chain(washrooms)
            .chain([Basin { at: (440.0, 130.0) }, Basin { at: (515.0, 130.0) }])
            .collect(),
        ..Layout::default()
    }
}
