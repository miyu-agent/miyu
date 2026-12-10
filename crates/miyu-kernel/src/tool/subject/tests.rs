//! `subject` 的测试：字符串、数组都读得成，写回去照原样；空数组、别的写法读不成；取第一个有值的，全没值的没有。

use serde_json::json;

use super::*;

fn read(value: Value) -> Result<Subject, serde_json::Error> {
    serde_json::from_value(value)
}

#[test]
fn a_name_or_a_list_of_names_reads_and_writes_back_as_written() {
    let one = read(json!("text")).expect("字符串读得成");
    assert_eq!(one.names(), ["text"]);
    assert_eq!(serde_json::to_value(&one).expect("写得出"), json!("text"));
    let many = read(json!(["text", "request", "files"])).expect("数组读得成");
    assert_eq!(many.names(), ["text", "request", "files"]);
    assert_eq!(many.first(), "text");
    assert_eq!(
        serde_json::to_value(&many).expect("写得出"),
        json!(["text", "request", "files"])
    );
    let single = read(json!(["text"])).expect("一个的数组读得成");
    assert_eq!(
        serde_json::to_value(&single).expect("写得出"),
        json!("text"),
        "一个的写成字符串，和旧的写法一样"
    );
}

#[test]
fn an_empty_list_and_other_shapes_do_not_read() {
    for bad in [
        json!([]),
        json!(3),
        json!(["text", 3]),
        json!({"a": "b"}),
        json!(null),
    ] {
        assert!(read(bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn the_first_parameter_with_a_value_is_picked() {
    let subject = read(json!(["text", "request", "files"])).expect("读得成");
    // 只带了 request 的：照 request（PK-H1 的例子，原来标题后面是空的）。
    let args = json!({"user": 1, "request": "send the photo"});
    assert_eq!(subject.pick(&args), Some(("request", "send the photo")));
    // 前面的是空的、不是字的跳过；数组取头一项。
    let args = json!({"text": "", "request": 7, "files": ["/tmp/a.png", "/tmp/b.png"]});
    assert_eq!(subject.pick(&args), Some(("files", "/tmp/a.png")));
    // 前面的有值就照前面的。
    let args = json!({"text": "hi", "request": "later"});
    assert_eq!(subject.pick(&args), Some(("text", "hi")));
}

#[test]
fn nothing_is_picked_when_no_parameter_has_a_value() {
    let subject = read(json!(["text", "files"])).expect("读得成");
    for args in [
        json!({}),
        json!({"text": "", "files": []}),
        json!({"files": [""]}),
        json!({"files": [3]}),
        json!({"user": 1}),
    ] {
        assert_eq!(subject.pick(&args), None, "{args}");
    }
    // 只写一个的照旧：有值照它，没值的没有。
    let one = Subject::one("path");
    assert_eq!(one.pick(&json!({"path": "a.txt"})), Some(("path", "a.txt")));
    assert_eq!(one.pick(&json!({"path": ""})), None);
}
