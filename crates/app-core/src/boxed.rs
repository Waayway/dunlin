use std::future::Future;
use std::pin::Pin;

/// A boxed, `Send` future. Lets service traits return futures from a method without
/// generics or RPITIT, which is what makes `Arc<dyn Catalog>` (and friends) possible.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
