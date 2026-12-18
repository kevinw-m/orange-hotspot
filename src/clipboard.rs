use clipboard_win::{formats, Clipboard, ErrorCode, Setter};

/// 直接写入 Windows Unicode 剪贴板，绕开界面框架输出事件造成的复制延迟或丢失。
pub fn set_text(value: &str) -> Result<(), ErrorCode> {
    let _clipboard = Clipboard::new_attempts(10)?;
    formats::Unicode.write_clipboard(&value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipboard_win::{formats, get_clipboard};

    #[test]
    #[ignore = "会临时覆盖当前 Windows 剪贴板，需显式运行"]
    fn writes_unicode_text_to_native_clipboard() {
        let expected = "热橙剪贴板测试 123";
        set_text(expected).expect("write clipboard");
        let actual: String = get_clipboard(formats::Unicode).expect("read clipboard");
        assert_eq!(actual, expected);
    }
}
