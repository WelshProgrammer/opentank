use super::*;

fn chunk(id: &str, data: &[u8]) -> Vec<u8> {
    let mut out = id.as_bytes().to_vec();
    out.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn form(kind: &str, chunks: &[Vec<u8>]) -> Vec<u8> {
    chunk("FORM", &[kind.as_bytes().to_vec(), chunks.concat()].concat())
}

#[test]
fn a_form_lists_its_chunks_and_odd_chunks_are_padded() {
    let inner = form("CDAT", &[chunk("LEAF", b"abc")]);
    let file = form(
        "CDAT",
        &[
            chunk("ODD ", b"12345"),
            chunk("WRAP", &chunk("BODY", &inner)),
            chunk("NONE", b""),
        ],
    );
    let parsed = Form::parse(&file, Id::CDAT).unwrap();
    assert_eq!(parsed.kind(), Id::CDAT);
    let ids: Vec<String> = parsed
        .chunks()
        .map(|chunk| chunk.unwrap().id.to_string())
        .collect();
    assert_eq!(ids, ["ODD ", "WRAP", "NONE"]);
    assert_eq!(parsed.chunk(Id(*b"ODD ")).unwrap().data, b"12345");
    assert_eq!(parsed.chunk(Id(*b"NONE")).unwrap().data, b"");
    assert_eq!(parsed.chunk(Id(*b"GONE")), Err(Error::Missing(Id(*b"GONE"))));

    let body = parsed.chunk(Id(*b"WRAP")).unwrap().child(Id::BODY).unwrap();
    let nested = Form::parse(body.data, Id::CDAT).unwrap();
    assert_eq!(nested.chunk(Id(*b"LEAF")).unwrap().data, b"abc");
}

#[test]
fn an_odd_last_chunk_may_lack_its_pad_byte() {
    let mut bytes = chunk("LAST", b"abc");
    bytes.pop();
    let all: Vec<Chunk<'_>> = chunks(&bytes).map(Result::unwrap).collect();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].data, b"abc");
}

#[test]
fn malformed_files_are_errors() {
    let file = form("CDAT", &[chunk("ONE ", b"1234"), chunk("TWO ", b"5678")]);
    for len in 0..file.len() {
        assert!(Form::parse(&file[..len], Id::CDAT).is_err(), "length {len}");
    }
    let mut longer = file.clone();
    longer.push(0);
    assert_eq!(Form::parse(&longer, Id::CDAT), Err(Error::Trailing(1)));
    assert_eq!(
        Form::parse(&file, Id(*b"ILBM")),
        Err(Error::FormType {
            expected: Id(*b"ILBM"),
            found: Id::CDAT
        })
    );
    assert_eq!(
        Form::parse(&chunk("LIST", b"CDAT"), Id::CDAT),
        Err(Error::NotAForm(Id(*b"LIST")))
    );
    assert!(matches!(
        Form::parse(&chunk("FORM", b"CD"), Id::CDAT),
        Err(Error::Truncated(_))
    ));

    let mut cut = file;
    let last_size = cut.len() - 5;
    cut[last_size] = 9;
    let parsed = Form::parse(&cut, Id::CDAT).unwrap();
    let results: Vec<bool> = parsed.chunks().map(|chunk| chunk.is_ok()).collect();
    assert_eq!(results, [true, false]);
    assert!(matches!(parsed.chunk(Id(*b"TWO ")), Err(Error::Truncated(_))));
    assert_eq!(parsed.chunk(Id(*b"ONE ")).unwrap().data, b"1234");
    assert_eq!(Id([b'A', 0, b'\n', 200]).to_string(), "A\\x00\\n\\xc8");
}

#[test]
fn fields_are_big_endian_in_a_data_child_and_each_era_has_a_chunk() {
    let bytes = chunk("ITEM", &chunk("DATA", &[1, 2, 3]));
    let item = chunks(&bytes).next().unwrap().unwrap();
    assert_eq!(item.fields(3).map(|data| u16_at(data, 1)), Ok(Ok(515)));
    assert_eq!(
        item.fields(4),
        Err(Error::ShortData {
            id: Id(*b"ITEM"),
            len: 3
        })
    );
    assert!(u16_at(&[1, 2, 3], 2).is_err());

    let medieval = form("CDAT", &[chunk("LEAF", b"ab")]);
    let file = form("CDAT", &[chunk("MEDI", &chunk("BODY", &medieval))]);
    let parsed = Form::parse(&file, Id::CDAT).unwrap();
    let era = parsed.era(Era::Medieval).unwrap();
    assert_eq!(era.chunk(Id(*b"LEAF")).unwrap().data, b"ab");
    assert_eq!(parsed.era(Era::Future), Err(Error::Missing(Id(*b"FUTU"))));
}
