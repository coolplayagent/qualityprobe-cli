//! `#[qualityprobe::spec("SPEC-ID", method)]` turns a Rust function into a named
//! test bound to a qualityprobe specification.
//!
//! ```ignore
//! #[qualityprobe::spec("FLATTEN-01", property)]
//! fn same_image_skips_flatten() { /* ... */ }
//! ```
//!
//! The attribute only adds `#[test]`; the binding itself is recovered by the
//! qualityprobe CLI from the attribute text in the consumer's sources, so the
//! expansion carries no runtime marker.
use proc_macro::TokenStream;
use syn::{parse_macro_input, ItemFn, LitStr, Token};

/// Supported verification methods, matching the CLI's `method` vocabulary.
#[derive(Clone, Copy)]
enum Method {
    Example,
    Property,
    Integration,
}

impl Method {
    fn parse(ident: &syn::Ident) -> Option<Self> {
        match ident.to_string().as_str() {
            "example" => Some(Self::Example),
            "property" => Some(Self::Property),
            "integration" => Some(Self::Integration),
            _ => None,
        }
    }
}

/// Reject IDs the CLI cannot round-trip through a TSV row.
fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("specification ID must not be empty".into());
    }
    if id.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(format!(
            "specification ID {id:?} must not contain whitespace or control characters"
        ));
    }
    Ok(())
}

/// Bind a test function to a specification.
///
/// ```ignore
/// #[qualityprobe::spec("SPEC-01", example)]
/// fn retains_a_pipe_character() { assert!(true); }
///
/// // When the test's Bazel target cannot be derived from its directory:
/// #[qualityprobe::spec("DIST-01", integration, target = "//:installed_skill_test")]
/// fn archive_runs_outside_the_repository() { /* ... */ }
/// ```
#[proc_macro_attribute]
pub fn spec(attr: TokenStream, item: TokenStream) -> TokenStream {
    let item = parse_macro_input!(item as ItemFn);
    let spec = parse_macro_input!(attr as SpecAttr);

    if let Err(error) = validate_id(&spec.id.value()) {
        return syn::Error::new(spec.id.span(), error)
            .to_compile_error()
            .into();
    }
    if item.sig.asyncness.is_some() {
        return syn::Error::new_spanned(
            &item.sig,
            "#[qualityprobe::spec] does not support async fn; use a blocking test",
        )
        .to_compile_error()
        .into();
    }

    let expanded = quote::quote! {
        #[test]
        #[allow(non_snake_case)]
        #item
    };
    expanded.into()
}

/// `("SPEC-ID", method)` or `("SPEC-ID", method, target = "//pkg:target")`.
struct SpecAttr {
    id: LitStr,
    #[allow(dead_code)]
    method: Method,
    #[allow(dead_code)]
    target: Option<LitStr>,
}

impl syn::parse::Parse for SpecAttr {
    fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
        let id: LitStr = input.parse()?;
        let _: Token![,] = input.parse()?;
        let method: syn::Ident = input.parse()?;
        let method = Method::parse(&method).ok_or_else(|| {
            syn::Error::new(method.span(), "expected example, property or integration")
        })?;
        let target = if input.peek(Token![,]) {
            let _: Token![,] = input.parse()?;
            let key: syn::Ident = input.parse()?;
            if key != "target" {
                return Err(syn::Error::new(key.span(), "expected `target = \"//pkg:target\"`"));
            }
            let _: Token![=] = input.parse()?;
            Some(input.parse::<LitStr>()?)
        } else {
            None
        };
        if !input.is_empty() {
            return Err(input.error("expected `\"SPEC-ID\", method` or `\"SPEC-ID\", method, target = \"//pkg:target\"`"));
        }
        Ok(Self { id, method, target })
    }
}
