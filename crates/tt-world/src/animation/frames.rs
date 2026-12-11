//! The frames of the five groups of animations: the four eras and the shared set.

use super::{Run, Sequence};

/// The models `first` to `last`, a step each.
const fn run(first: u16, last: u16) -> Run {
    held(first, last, 1)
}

/// The models `first` to `last`, `steps` steps each.
const fn held(first: u16, last: u16, steps: u8) -> Run {
    Run {
        first,
        last,
        steps,
        times: 1,
    }
}

/// The models `first` to `last`, a step each, `times` times over.
const fn over(first: u16, last: u16, times: u8) -> Run {
    Run {
        first,
        last,
        steps: 1,
        times,
    }
}

const fn once(runs: &'static [Run]) -> Sequence {
    Sequence { repeats: false, runs }
}

const fn looped(runs: &'static [Run]) -> Sequence {
    Sequence { repeats: true, runs }
}

const STONE_AGE: [Sequence; 15] = [
    looped(&[run(72, 84)]),
    once(&[run(100, 104)]),
    once(&[run(114, 105)]),
    once(&[run(105, 114)]),
    once(&[held(128, 132, 2)]),
    looped(&[run(0, 1)]),
    looped(&[run(2, 3)]),
    looped(&[run(4, 5)]),
    looped(&[run(6, 7)]),
    once(&[run(20, 29), held(30, 30, 60), run(17, 20)]),
    once(&[run(31, 36)]),
    once(&[held(38, 42, 2), held(38, 38, 2)]),
    once(&[held(11, 16, 2)]),
    once(&[run(49, 53), run(49, 49)]),
    once(&[run(43, 48)]),
];

const MEDIEVAL: [Sequence; 19] = [
    looped(&[run(201, 213)]),
    once(&[held(277, 281, 2)]),
    looped(&[run(240, 244)]),
    once(&[run(254, 245)]),
    once(&[run(245, 254)]),
    once(&[run(256, 265)]),
    once(&[run(265, 256)]),
    once(&[held(267, 270, 3)]),
    once(&[held(271, 274, 3)]),
    looped(&[run(134, 135)]),
    looped(&[run(136, 137)]),
    looped(&[run(138, 139)]),
    looped(&[run(140, 141)]),
    once(&[held(157, 157, 2), held(153, 157, 2)]),
    once(&[run(146, 151)]),
    once(&[run(163, 168)]),
    once(&[over(159, 162, 7), run(159, 160)]),
    once(&[held(183, 192, 2), held(189, 183, 2)]),
    once(&[run(172, 181), held(182, 182, 40), run(169, 172)]),
];

const MODERN: [Sequence; 20] = [
    looped(&[run(349, 356)]),
    once(&[held(416, 420, 2)]),
    looped(&[run(379, 383)]),
    once(&[run(393, 384)]),
    once(&[run(384, 393)]),
    once(&[run(395, 404)]),
    once(&[run(404, 395)]),
    once(&[held(406, 409, 3)]),
    once(&[held(410, 413, 3)]),
    looped(&[run(283, 284)]),
    looped(&[run(285, 286)]),
    looped(&[run(287, 288)]),
    looped(&[run(289, 290)]),
    looped(&[run(291, 292)]),
    once(&[over(299, 300, 15), run(298, 298)]),
    once(&[run(307, 313)]),
    looped(&[run(331, 334)]),
    once(&[run(314, 320)]),
    once(&[run(301, 305)]),
    once(&[run(321, 325), over(322, 325, 18)]),
];

const FUTURE: [Sequence; 20] = [
    once(&[held(553, 557, 2)]),
    looped(&[run(513, 517)]),
    once(&[run(527, 518)]),
    once(&[run(518, 527)]),
    once(&[run(529, 538)]),
    once(&[run(538, 529)]),
    once(&[held(540, 543, 3)]),
    once(&[held(544, 547, 3)]),
    looped(&[run(423, 424)]),
    looped(&[run(425, 426)]),
    looped(&[run(427, 428)]),
    looped(&[run(429, 430)]),
    looped(&[run(431, 432)]),
    once(&[over(448, 451, 10), run(448, 448)]),
    once(&[run(452, 456)]),
    once(&[held(457, 463, 3), held(457, 457, 3)]),
    once(&[run(442, 447), run(442, 442)]),
    looped(&[run(549, 551)]),
    once(&[held(437, 441, 2)]),
    once(&[run(464, 468), run(464, 464)]),
];

const HALF_ONE_WAY: [Run; 3] = [held(814, 816, 2), held(817, 817, 4), held(816, 815, 2)];
const HALF_OTHER_WAY: [Run; 3] = [held(818, 820, 2), held(821, 821, 4), held(820, 819, 2)];
const SHEEP_STEPS_ONE_WAY: [Run; 6] = both(HALF_ONE_WAY, HALF_OTHER_WAY);
const SHEEP_STEPS_OTHER_WAY: [Run; 6] = both(HALF_OTHER_WAY, HALF_ONE_WAY);

const fn both(first: [Run; 3], then: [Run; 3]) -> [Run; 6] {
    [first[0], first[1], first[2], then[0], then[1], then[2]]
}

const SHARED: [Sequence; 39] = [
    once(&[run(899, 908)]),
    once(&[run(908, 899)]),
    once(&[held(910, 913, 3)]),
    once(&[held(914, 917, 3)]),
    looped(&[run(559, 560)]),
    looped(&[run(561, 562)]),
    once(&[run(834, 838)]),
    once(&[over(839, 853, 2)]),
    once(&[run(854, 861)]),
    once(&[run(862, 866)]),
    once(&[run(867, 871)]),
    once(&[run(872, 875), run(874, 872)]),
    once(&[over(876, 879, 5)]),
    once(&[run(822, 833)]),
    looped(&[run(663, 663)]),
    looped(&[run(663, 663)]),
    looped(&[run(664, 664)]),
    looped(&[run(664, 664)]),
    looped(&[held(670, 670, 4), run(671, 674), held(675, 675, 6), run(674, 671)]),
    looped(&[held(673, 673, 250)]),
    looped(&[run(669, 665), run(666, 668)]),
    looped(&[run(669, 665), run(666, 668)]),
    looped(&[run(680, 684)]),
    looped(&[run(726, 733)]),
    looped(&[run(734, 742)]),
    once(&[held(743, 754, 2)]),
    looped(&[run(755, 757), held(758, 762, 2), run(763, 765)]),
    looped(&[run(766, 772)]),
    looped(&[run(773, 780)]),
    once(&[run(781, 790)]),
    looped(&[run(791, 799)]),
    looped(&[run(800, 808)]),
    once(&[run(809, 809), held(810, 812, 2), run(813, 813)]),
    looped(&SHEEP_STEPS_ONE_WAY),
    looped(&SHEEP_STEPS_OTHER_WAY),
    once(&[run(942, 946)]),
    once(&[run(947, 952)]),
    once(&[run(933, 941)]),
    once(&[run(965, 973)]),
];

/// The groups by the top 4 bits of an animation number.
pub(super) const GROUPS: [&[Sequence]; 5] = [&STONE_AGE, &MEDIEVAL, &MODERN, &FUTURE, &SHARED];
