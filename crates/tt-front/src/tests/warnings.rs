//! The warnings of item kinds the front end has no routine for.

use tt_formats::testutil::logged;

use super::*;

const UNKNOWN_ID: u16 = 900;

#[test]
fn an_item_of_kind_17_is_warned_of_as_its_screen_comes_up_and_once_as_it_is_pressed_and_released() {
    let mut assets = assets();
    let main = assets.screens[Screen::MainMenu.index()].as_mut().unwrap();
    main.front.push(item(ItemKind::Kind17, UNKNOWN_ID, (110, 10)));
    let place = (main.front.len() - 1).to_string();
    let ((), logs) = logged(|| {
        let mut front = FrontEnd::new(assets, palette(), CONFIG, Box::new(Files::default()), 0);
        click(&mut front, (111, 11), 100);
        click(&mut front, (111, 11), 200);
    });
    let warnings: Vec<_> = logs
        .iter()
        .filter(|log| log.level == tracing::Level::WARN)
        .collect();
    let field = |at: usize, name: &str| warnings[at].field(name).map(str::to_owned);
    assert_eq!(warnings.len(), 3, "{warnings:#?}");
    assert_eq!(
        field(0, "message").as_deref(),
        Some("An unknown front end item kind ID: 17 was wanted but is not implemented")
    );
    assert_eq!(
        field(1, "message").as_deref(),
        Some("An unknown front end item kind ID: 17 was called but is not implemented")
    );
    assert_eq!(field(1, "why").as_deref(), Some("pressed"));
    assert_eq!(field(2, "why").as_deref(), Some("released"));
    for at in 0..3 {
        assert_eq!(field(at, "id").as_deref(), Some("17"));
        assert_eq!(field(at, "item"), Some(place.clone()));
        assert_eq!(field(at, "item_id").as_deref(), Some("900"));
        assert_eq!(field(at, "screen").as_deref(), Some("MainMenu"));
    }
}
