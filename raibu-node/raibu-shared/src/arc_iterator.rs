use std::{mem, sync::Arc};

use bytes::{Buf, Bytes};

#[derive(Debug, Clone)]
pub struct ArcIterator<T> {
    inner: Option<Arc<[T]>>,
    index: usize,
}

impl<T> ArcIterator<T> {
    pub const fn new(arc: Arc<[T]>) -> Self {
        Self {
            inner: Some(arc),
            index: 0,
        }
    }

    #[must_use]
    pub const fn empty() -> Self {
        Self {
            inner: None,
            index: 0,
        }
    }
}

impl ArcIterator<Bytes> {
    #[must_use]
    pub fn into_bytes_list(mut self) -> BytesList {
        BytesList {
            current: self.next(),
            inner: self,
        }
    }
}

impl<T: Clone> Iterator for ArcIterator<T> {
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        let Some(item) = self.inner.as_ref()?.get(self.index) else {
            self.inner = None;

            return None;
        };

        self.index += 1;

        Some(item.clone())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let Some(total_length) = self.inner.as_ref().map(|inner| inner.len()) else {
            return (0, Some(0));
        };
        let left = total_length - self.index;

        (left, Some(left))
    }
}

impl<T: Clone> ExactSizeIterator for ArcIterator<T> {}

#[derive(Debug, Clone)]
pub struct BytesList {
    inner: ArcIterator<Bytes>,
    current: Option<Bytes>,
}

impl BytesList {
    pub fn new(list: Arc<[Bytes]>) -> Self {
        let mut iter = ArcIterator::new(list);

        Self {
            current: iter.next(),
            inner: iter,
        }
    }

    pub fn next_bytes(&mut self) -> Option<Bytes> {
        let current = mem::take(&mut self.current)?;

        self.current = self.inner.next();

        Some(current)
    }
}

impl Buf for BytesList {
    fn remaining(&self) -> usize {
        self.current.as_ref().map_or(0, bytes::Buf::remaining)
            + self.inner.inner.as_ref().map_or(0, |list| {
                list[self.inner.index..]
                    .iter()
                    .fold(0, |total, item| total + item.remaining())
            })
    }

    fn chunk(&self) -> &[u8] {
        self.current.as_deref().unwrap_or(&[])
    }

    fn advance(&mut self, mut cnt: usize) {
        while cnt != 0 {
            if let Some(current) = &mut self.current {
                if cnt > current.remaining() {
                    cnt -= current.remaining();

                    self.current = self.inner.next();
                } else {
                    cnt = 0;

                    current.advance(cnt);
                }
            } else {
                panic!("A call was made to advance with a cnt less than self.remaining()");
            }
        }
    }
}
