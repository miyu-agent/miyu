//! `/etc/passwd` 的读法（施工 SEC-8）。

use super::*;

#[test]
fn passwd_lines_give_names_and_homes() {
    let text = "# comment\nroot:x:0:0:root:/root:/bin/bash\n\nbob:x:1000:1000:Bob,,,:/home/bob:/bin/zsh\n+nis::::::\nodd:x:1:1::relative:/bin/sh\nshort:x:1\n_www:*:70:70:World Wide Web Server:/Library/WebServer:/usr/bin/false\n";
    assert_eq!(
        passwd(text),
        [
            ("root".to_string(), "/root".to_string()),
            ("bob".to_string(), "/home/bob".to_string()),
            ("_www".to_string(), "/Library/WebServer".to_string()),
        ]
    );
}

#[test]
fn nothing_is_read_without_a_tilde() {
    assert!(users("rm -rf /tmp/x", Some("/home/me")).is_empty());
}
