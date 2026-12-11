use super::*;

fn items() -> Vec<Vec<u8>> {
    DotPictures::SIZES
        .iter()
        .map(|(width, height)| vec![1; width * height])
        .collect()
}

#[test]
fn the_five_pictures_are_read_at_their_sizes() {
    let items = items();
    let dots = DotPictures::read(items.iter().map(Vec::as_slice)).unwrap();
    let (width, pixels) = dots.picture(2).unwrap();
    assert_eq!((width, pixels.len()), (287, 287 * 91));
    assert_eq!(dots.picture(5), None);
}

#[test]
fn a_short_picture_or_a_missing_item_is_refused() {
    let mut items = items();
    items[3].pop();
    assert_eq!(
        DotPictures::read(items.iter().map(Vec::as_slice)),
        Err(Error::Size {
            item: 3,
            len: 299 * 160 - 1,
            width: 299,
            height: 160
        })
    );
    assert_eq!(
        DotPictures::read(items[..4].iter().map(Vec::as_slice)),
        Err(Error::Count(4))
    );
}
