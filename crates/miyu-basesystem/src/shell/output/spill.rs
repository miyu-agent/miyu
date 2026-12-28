//! 太长的输出边读边存盘（施工 SO-1）：内存里要丢中间那一段了才建文件，之前读到的都还在内存里，一并写进去；一直没丢过、只是
//! 给她看时要截的，读完了再从内存里写。没超过上限的一次盘都不碰。存在哪、上限、怎么清在 [`miyu_store::outputs`]。
//!
//! 写进去的和给她看的一样：解好的字，`\r\n` 换成 `\n`。二进制的不存。建不成、写不进的记一行，删掉半份，之后不再试：命令照跑，
//! 结果照没有文件的说。

use std::cell::Cell;
use std::io;
use std::path::PathBuf;

use miyu_store::outputs::{Output, Saved};

use super::{Crlf, Decoder, binary};

/// 存盘走到哪了。
#[derive(Debug, Default)]
pub(super) enum Spill {
    /// 不存：没交位置（会话外面的调用）、开头是二进制的、写不进。
    #[default]
    Off,
    /// 还没建，建的话放在这里。
    Ready(PathBuf),
    /// 边读边写着。
    Writing(Box<Writing>),
    /// 存好了。
    Done(Stored),
}

/// 正在写的一份，和切在两段中间的字、行尾。
#[derive(Debug)]
pub(super) struct Writing {
    output: Output,
    decoder: Decoder,
    crlf: Crlf,
}

/// 存好的一份：路径没写给她看过的（调用被叫停、丢掉了，结果没人要），丢掉时文件跟着删。
#[derive(Debug)]
pub(super) struct Stored {
    saved: Saved,
    told: Cell<bool>,
}

impl Drop for Stored {
    fn drop(&mut self) {
        if !self.told.get() {
            drop(std::fs::remove_file(&self.saved.path));
        }
    }
}

impl Writing {
    /// 接着写读到的一段；写满了的不再解。
    fn write(&mut self, chunk: &[u8]) -> io::Result<()> {
        if self.output.full() {
            return Ok(());
        }
        let text = self.decoder.push(chunk);
        self.output.write(&self.crlf.push(&text))
    }

    /// 读完了：剩下的写进去，交回存好的；文件被别处删了的没有。
    fn finish(mut self) -> io::Result<Option<Saved>> {
        let rest = self.decoder.finish();
        let rest = self.crlf.push(&rest) + &self.crlf.finish();
        self.output.write(&rest)?;
        Ok(self.output.finish())
    }
}

impl Spill {
    /// 内存里要丢了，或者已经丢过：`kept` 是还没丢时内存里的整份（含 `chunk`），头一次写它，之后只写 `chunk`。
    pub(super) fn dropping(&mut self, chunk: &[u8], kept: impl FnOnce() -> Vec<u8>) {
        *self = match std::mem::take(self) {
            Spill::Ready(place) => {
                let kept = kept();
                match binary::binary(&kept) {
                    true => Spill::Off,
                    false => begun(place, &kept),
                }
            }
            Spill::Writing(mut writing) => match writing.write(chunk) {
                Ok(()) => Spill::Writing(writing),
                Err(error) => failed(&error),
            },
            other => other,
        };
    }

    /// 读完了。`cut` 说给她看的截没截：没截的（二进制的也算）不留文件；截了、还没建的从内存里的整份 `kept` 写。
    pub(super) fn settle(&mut self, cut: bool, kept: impl FnOnce() -> Vec<u8>) {
        if !cut {
            *self = Spill::Off;
            return;
        }
        if let Spill::Ready(place) = self {
            *self = begun(std::mem::take(place), &kept());
        }
        *self = match std::mem::take(self) {
            Spill::Writing(writing) => match writing.finish() {
                Ok(Some(saved)) => Spill::Done(Stored {
                    saved,
                    told: Cell::new(false),
                }),
                Ok(None) => Spill::Off,
                Err(error) => failed(&error),
            },
            other => other,
        };
    }

    /// 存好的那一份，拿去写给她看：从这时起文件留着。
    pub(super) fn saved(&self) -> Option<&Saved> {
        match self {
            Spill::Done(stored) => {
                stored.told.set(true);
                Some(&stored.saved)
            }
            _ => None,
        }
    }
}

/// 在 `place` 建一份，写进读到的头一截 `kept`。
fn begun(place: PathBuf, kept: &[u8]) -> Spill {
    let writing = Output::create(&place).and_then(|output| {
        let mut writing = Writing {
            output,
            decoder: Decoder::default(),
            crlf: Crlf::default(),
        };
        writing.write(kept)?;
        Ok(writing)
    });
    match writing {
        Ok(writing) => Spill::Writing(Box::new(writing)),
        Err(error) => failed(&error),
    }
}

/// 存不成：记一行，不再试。
fn failed(error: &io::Error) -> Spill {
    tracing::warn!(target: "miyu::shell", error = %error, "long output not saved");
    Spill::Off
}
