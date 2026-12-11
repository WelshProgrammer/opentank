//! Draws every model of a player's own image of the retail CD and compares the polygons and the
//! pixels with what `tanktics.exe` itself makes of them. The tests are ignored unless asked
//! for, and take the image from `OPENTANK_IMAGE`, the path of an `.mds` descriptor or a `.cue`
//! sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-models -- --ignored
//! ```
//!
//! Only counts and hashes of what was drawn are asserted; no game data lives here.

use sha2::{Digest as _, Sha256};
use tt_disc::testutil::real;
use tt_formats::era::EraSet;
use tt_formats::hash::hex;
use tt_formats::kali::Chunk;
use tt_formats::model::{FaceFlags, ModelSet};
use tt_formats::parallel;
use tt_formats::shade::{LIGHT_TABLES, LightTable, SHADE_TABLES, ShadeTable};
use tt_formats::texture::TexturePage;
use tt_models::{
    Clip, Eye, Light, ListNumber, Matrix, Paint, Painter, Placement, Polygon, PolygonList, Scene, ShadeArray,
    Surface, view,
};

/// The level every placement's ambient level is given.
const AMBIENT: u8 = 17;

/// The instance matrix: a turn of 30 degrees about the y axis.
const INSTANCE: Matrix = Matrix::new([[56_756, 0, 32_768, 0], [0, 65_536, 0, 0], [-32_768, 0, 56_756, 0]]);

/// The polygons all five items come to.
const POLYGONS: usize = 28_731;

/// What `tanktics.exe` makes of one item of the model chunk, each model drawn on its own on a
/// cleared surface: the SHA-256 of the polygons in the order they are drawn, and of the
/// surface after each model.
struct Expected {
    polygons: &'static str,
    pixels: &'static str,
}

/// The five items of the model chunk, in order.
const ITEMS: [Expected; EraSet::ALL.len()] = [
    Expected {
        polygons: "c9412dd1302d85c8e077d97d6d3dfdd8842a613544e50f62b855a9fbb7e7c9cc",
        pixels: "7a7e50f71bdf5b6d0db05a633adf50cd8fcf410d6a64695721f2bab31991de82",
    },
    Expected {
        polygons: "0be32612eb60bf86673844401860df7889735021b6543005270ab6feb235a83d",
        pixels: "9db08a4975f6fc7d0d462ea2b14519ffca31b1db5e0f7d6b90a79959e39045f8",
    },
    Expected {
        polygons: "8d6403307ca535db23d946c0baa54ca07d7869fd3614895aa88613f726f0362e",
        pixels: "4968f7720b86d4341263fea8739fcff2a7b9f24e597274a5aa8f1f927e134d16",
    },
    Expected {
        polygons: "a0270a5b1597aa48251afdae5a4759441fde6edc3d13a51e0f165bc30e6b8c01",
        pixels: "9c69e24cd989945bebb086928ad0c34e59fe835ad2def0485ab5b7aa60f7bbdf",
    },
    Expected {
        polygons: "a4174684378c7dc00d8e9480b682c2cc4e69418d20bc13269928bb2f2d4ff008",
        pixels: "c1c32cb822542fe8439dedfc9d3e12f692783d1771e3f6ef4d23bf287a7211d5",
    },
];

/// Feeds one polygon to `hash`: the key, the shade row, the flags, the vertex count and the
/// vertices, then the page and the texture coordinates or the colour.
fn feed(hash: &mut Sha256, polygon: &Polygon) {
    let vertices = polygon.vertices();
    hash.update(polygon.key().to_le_bytes());
    hash.update([polygon.shade_row()]);
    hash.update(polygon.flags().bits().to_le_bytes());
    hash.update(u16::try_from(vertices.len()).expect("at most four").to_le_bytes());
    for vertex in vertices {
        hash.update(vertex.x.to_le_bytes());
        hash.update(vertex.y.to_le_bytes());
    }
    match polygon.paint() {
        Paint::Colour(colour) => hash.update([colour]),
        Paint::Texture { page, texels } => {
            hash.update(page.to_le_bytes());
            for texel in &texels[..vertices.len()] {
                hash.update([texel.u, texel.v]);
            }
        }
    }
}

/// What drawing one item came to.
struct Drawn {
    polygons: String,
    pixels: String,
    count: usize,
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_model_draws_as_the_original_draws_it() {
    let pack = real::pack();
    let sets: Vec<ModelSet> = pack.parse_items(Chunk::Models).expect("the model items parse");
    let pages: Vec<TexturePage<'_>> = pack.parse_items(Chunk::Textures).expect("the pages parse");
    let tables: Vec<ShadeTable<'_>> = pack
        .parse_items(Chunk::ShadeTables)
        .expect("the shade tables parse");
    let tables: [ShadeTable<'_>; SHADE_TABLES] = tables.try_into().expect("seven shade tables");
    let shades = ShadeArray::new(tables);
    let lights: Vec<LightTable<'_>> = pack
        .parse_items(Chunk::LightTables)
        .expect("the light tables parse");
    let lights: [LightTable<'_>; LIGHT_TABLES] = lights.try_into().expect("four light tables");
    let scene = Scene {
        view: view(Eye::default()),
        light: Light::GAME,
        ambient: 0,
    };
    let placement = Placement {
        ambient: AMBIENT,
        ..Placement::new(INSTANCE)
    };

    let drawn = parallel::try_map(&EraSet::ALL, |_, &set| {
        let first = TexturePage::item(set, 0).expect("every set has a page");
        let painter = Painter::new(shades, lights, &pages[first..first + TexturePage::count(set)]);
        let mut list = PolygonList::new(ListNumber::Sorted);
        let mut surface = Surface::game();
        let (mut polygons, mut pixels, mut count) = (Sha256::new(), Sha256::new(), 0);
        for (number, model) in sets[ModelSet::item(set)].models().iter().enumerate() {
            list.clear();
            list.add(&scene, &placement, model)
                .map_err(|error| format!("{set:?} model {number}: {error}"))?;
            list.sort();
            surface.clear(0);
            for polygon in list.polygons() {
                feed(&mut polygons, polygon);
                assert!(polygon.flags().difference(FaceFlags::TEXTURED).is_empty());
                painter
                    .draw(&mut surface, polygon)
                    .map_err(|error| format!("{set:?} model {number}: {error}"))?;
            }
            count += list.polygons().len();
            pixels.update(surface.pixels());
        }
        Ok::<_, String>((
            ModelSet::item(set),
            Drawn {
                polygons: hex(&polygons.finalize()),
                pixels: hex(&pixels.finalize()),
                count,
            },
        ))
    })
    .expect("every polygon takes a fill this crate has");

    assert_eq!(
        drawn.iter().map(|(_, drawn)| drawn.count).sum::<usize>(),
        POLYGONS
    );
    for (item, drawn) in &drawn {
        assert_eq!(
            drawn.polygons, ITEMS[*item].polygons,
            "the polygons of item {item}"
        );
    }
    for (item, drawn) in &drawn {
        assert_eq!(drawn.pixels, ITEMS[*item].pixels, "the pixels of item {item}");
    }
}

/// The clipping rectangle of the see-through test.
const CUT: Clip = Clip {
    x0: 340,
    y0: 250,
    x1: 400,
    y1: 300,
};

/// What every model comes to with one value of the placement's flags, each model drawn over
/// a patterned surface: the SHA-256 of the polygons in the order they are drawn, of the surface
/// after each model drawn with no clipping rectangle, and of the surface after each model
/// drawn within [`CUT`]. Each hash runs on through the five items in order.
///
/// `whole` is what the fill routines of `tanktics.exe` draw, with its triangle routine for
/// number 11 made to read the polygon's shade row. `cut` is that surface with
/// everything outside the rectangle put back to the pattern. The original's own clipping
/// routines differ from it by a row or a texel here and there.
struct SeeThrough {
    flags: u16,
    polygons: &'static str,
    whole: &'static str,
    cut: &'static str,
}

/// The five values the game gives a placement's flags, with 0, and with 4 and 24,588, which
/// pick the two fills that pass over texel 0.
const SEE_THROUGH: [SeeThrough; 8] = [
    SeeThrough {
        flags: 0,
        polygons: "ad2153ba88019a2294aa41967e8125d926dbb51cd38c0c76235d7a30555df66b",
        whole: "735774d958ef03d28a1486d8499ed2129a9cbccb65ab3ce29364b6e440024b99",
        cut: "8b2ab4fa27f62ca1d572bdcdd7d043d299e46a13030ee20e564b8a36c943d8be",
    },
    SeeThrough {
        flags: 4,
        polygons: "c8dcd910f4ca99234e3a4dae5a7bac3aed0f1e0a794ec93900d1614708a0f02c",
        whole: "408029067398f7baefb51086cd2519e62aa59ddc519e34fec104e2ad13259edc",
        cut: "6731b4533c5057da1dafb07febeb00e94179cc382db2afaf5ddca510fa5ac8e5",
    },
    SeeThrough {
        flags: 8_201,
        polygons: "86869afbeed4849220403d57d7cb4e46f1bc8636485f76a69ba3cfca24167d1e",
        whole: "b327746aad07c453d20ef40305ff38404ac4a3f6d61b906e9573a7fe219b303e",
        cut: "65ff9115f01e2b5f77e1efee43709dbed3b9413afe786a316cfde415b9495be2",
    },
    SeeThrough {
        flags: 16_393,
        polygons: "6659b110c76e6e290ff179bb3deffd4b355235d90a374ab27c7a9655476b2f13",
        whole: "bb488215e3dc104aa7559b79a147a414c9a01fc80dba4a66bfb393b4cf1a6cf9",
        cut: "cf3d6d0c5ddea28f8a0414ac09975e610330ef7116b80f589a77a5d85b35fc35",
    },
    SeeThrough {
        flags: 24_584,
        polygons: "da1e77ab550550aa0b72718332196b7fb6153c7077940afb8b44a947a4f2540b",
        whole: "bc9f40a969ddae7fba77e461f6e7b352d7ea59e2b50c887ec9bf814899c6c9c7",
        cut: "b27418b8bde249166d501a1c7d563b12548c5b5890a81add355e29a640d7f419",
    },
    SeeThrough {
        flags: 24_585,
        polygons: "708c5182e428b9427a327cdc0d8a25f29253d4667792306e724bd56fc6e9e0b8",
        whole: "2241c1a12432da08d97196bd94ed97274edb79238b22aacc8699e28ab5691a81",
        cut: "fb60d987be91cb8004fdea54ef3928e07d6b86f68e3ab65eb4da6c38dc94df15",
    },
    SeeThrough {
        flags: 24_588,
        polygons: "96b48063c2b089dea323e67ce8d892f7c8dec7ae59ca759a7be0c81fcc9241a4",
        whole: "b06a41e0b4764f33669dab1f608ca09bab11e5119bfe690f67aa2d07668f0846",
        cut: "345bbe62e1f4d5a4a4c69d73e72f394d722eb31917e4466783f6fa38804965c4",
    },
    SeeThrough {
        flags: 32_777,
        polygons: "d4358a29c6d6595565ab4a35d35a7e3ce7d23402b5d67e2f41bcaa5a023a0766",
        whole: "ea433ec4fa807a616c604afe08c65ca460cf8ddafdb11be190b920f7a57dddbc",
        cut: "ed74f47b2823dc4d129e0908aedac3f685e446ca0a089b46b36e16d7901fb4bb",
    },
];

/// The surface the see-through test draws over: the pixel at column x of row y, counted from
/// the top, is 5x + 3y cut to a byte.
fn pattern() -> Vec<u8> {
    let places = (0..Surface::GAME_HEIGHT).flat_map(|y| (0..Surface::GAME_WIDTH).map(move |x| (x, y)));
    places
        .map(|(x, y)| (5 * u32::from(x) + 3 * u32::from(y)).to_le_bytes()[0])
        .collect()
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_model_draws_see_through_and_cut_to_a_rectangle() {
    let pack = real::pack();
    let sets: Vec<ModelSet> = pack.parse_items(Chunk::Models).expect("the model items parse");
    let pages: Vec<TexturePage<'_>> = pack.parse_items(Chunk::Textures).expect("the pages parse");
    let tables: Vec<ShadeTable<'_>> = pack
        .parse_items(Chunk::ShadeTables)
        .expect("the shade tables parse");
    let tables: [ShadeTable<'_>; SHADE_TABLES] = tables.try_into().expect("seven shade tables");
    let shades = ShadeArray::new(tables);
    let lights: Vec<LightTable<'_>> = pack
        .parse_items(Chunk::LightTables)
        .expect("the light tables parse");
    let lights: [LightTable<'_>; LIGHT_TABLES] = lights.try_into().expect("four light tables");
    let scene = Scene {
        view: view(Eye::default()),
        light: Light::GAME,
        ambient: 0,
    };
    let pattern = pattern();

    let drawn = parallel::try_map(&SEE_THROUGH, |_, expected| {
        let placement = Placement {
            ambient: AMBIENT,
            flags: FaceFlags::from_bits_retain(expected.flags),
            ..Placement::new(INSTANCE)
        };
        let mut list = PolygonList::new(ListNumber::Sorted);
        let mut surface = Surface::game();
        let (mut polygons, mut whole, mut cut, mut count) = (Sha256::new(), Sha256::new(), Sha256::new(), 0);
        let mut in_item_order = EraSet::ALL;
        in_item_order.sort_by_key(|set| ModelSet::item(*set));
        for set in in_item_order {
            let first = TexturePage::item(set, 0).expect("every set has a page");
            let painter = Painter::new(shades, lights, &pages[first..first + TexturePage::count(set)]);
            for (number, model) in sets[ModelSet::item(set)].models().iter().enumerate() {
                let refused =
                    |error: String| format!("flags {}, {set:?} model {number}: {error}", expected.flags);
                list.clear();
                list.add(&scene, &placement, model)
                    .map_err(|error| refused(error.to_string()))?;
                list.sort();
                for (painter, hash) in [(painter, &mut whole), (painter.within(CUT), &mut cut)] {
                    surface.pixels_mut().copy_from_slice(&pattern);
                    painter
                        .draw_list(&mut surface, &list)
                        .map_err(|error| refused(error.to_string()))?;
                    hash.update(surface.pixels());
                }
                list.polygons()
                    .iter()
                    .for_each(|polygon| feed(&mut polygons, polygon));
                count += list.polygons().len();
            }
        }
        Ok::<_, String>((count, [polygons, whole, cut].map(|hash| hex(&hash.finalize()))))
    })
    .expect("every polygon is drawn");

    for (expected, (count, [polygons, whole, cut])) in SEE_THROUGH.iter().zip(&drawn) {
        let flags = expected.flags;
        assert_eq!(*count, POLYGONS, "flags {flags}");
        assert_eq!(polygons, expected.polygons, "the polygons with flags {flags}");
        assert_eq!(whole, expected.whole, "the whole surfaces with flags {flags}");
        assert_eq!(cut, expected.cut, "the cut surfaces with flags {flags}");
    }
}
