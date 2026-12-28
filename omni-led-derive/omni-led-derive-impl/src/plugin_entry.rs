use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{Ident, ItemFn};

syn::custom_keyword!(parse_options);

pub fn expand_plugin_entry_attr(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut inner: ItemFn = syn::parse2(item).unwrap();

    let parse_args = if attr.is_empty() {
        quote! { args.collect() }
    } else {
        if let Err(err) = syn::parse2::<parse_options>(attr) {
            return err.into_compile_error();
        }
        quote! {
            match ::clap::Parser::try_parse_from(args) {
                Ok(options) => options,
                Err(err) => {
                    _ = err.print();

                    if err.use_stderr() {
                        ::log::error!("{}", err);
                        return omni_led_api::c_api::MBQ_OMNI_LED_EXIT_ERROR as ::std::ffi::c_int;
                    }

                    ::log::info!("{}", err);
                    return omni_led_api::c_api::MBQ_OMNI_LED_EXIT_OK as ::std::ffi::c_int;
                }
            }
        }
    };

    let fn_name = inner.sig.ident.clone();
    let is_async = inner.sig.asyncness.is_some();

    let inner_name = Ident::new(&format!("__rust_{}", fn_name), Span::call_site());
    inner.sig.ident = inner_name.clone();
    inner.vis = syn::Visibility::Inherited;

    let call_inner = if is_async {
        quote! {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    #inner_name(plugin, args).await
                })
        }
    } else {
        quote! { #inner_name(plugin, args) }
    };

    let expanded = quote! {
        #inner

        #[unsafe(no_mangle)]
        pub extern "C" fn #fn_name(
            c_api: omni_led_api::c_api::OmniLedApi,
            argc:  ::std::os::raw::c_int,
            argv:  *mut *mut ::std::os::raw::c_char,
        ) -> ::std::os::raw::c_int {
            let result = ::std::panic::catch_unwind(|| {
                let api = omni_led_api::rust_api::OmniLedApi::new(c_api);
                let plugin = omni_led_api::new_plugin!(api);

                let args = unsafe { ::std::slice::from_raw_parts(argv, argc as usize) };
                let args = args
                    .iter()
                    .map(|arg| unsafe {
                        ::std::ffi::CStr::from_ptr(*arg)
                            .to_str()
                            .expect("Invalid UTF-8")
                    });
                let args = #parse_args;

                #call_inner;
                omni_led_api::c_api::MBQ_OMNI_LED_EXIT_OK as ::std::ffi::c_int
            });

            omni_led_api::rust_api::__panic_handler(result)
        }
    };

    expanded.into()
}
