use std::collections::HashSet;
use std::io;

use crate::applications::RegistryView;
use crate::platform::read_registry;

const PROVIDERS: &str = r"SOFTWARE\Classes\Installer\Dependencies";
const DEPENDENTS: &str = "Dependents";
const PRODUCT: &str = "";
const VIEWS: [RegistryView; 2] = [RegistryView::Machine64, RegistryView::User];

pub(super) struct Provider {
    pub name: String,
    pub product: String,
    pub dependents: Vec<String>,
}

pub(super) struct SharedProducts {
    products: HashSet<String>,
}

impl SharedProducts {
    pub fn read() -> io::Result<Self> {
        let mut providers = Vec::new();
        for view in VIEWS {
            for provider in read_registry(view, PROVIDERS, &[PRODUCT])? {
                if let Some(problem) = provider.problem {
                    return Err(io::Error::other(problem));
                }
                let path = format!(r"{PROVIDERS}\{}\{DEPENDENTS}", provider.name);
                let dependents = read_registry(view, &path, &[])?.into_iter();
                providers.push(Provider {
                    product: provider.find_text(PRODUCT).unwrap_or_default().into(),
                    dependents: dependents.map(|dependent| dependent.name).collect(),
                    name: provider.name,
                });
            }
        }
        Ok(Self::find(&providers))
    }

    pub fn find(providers: &[Provider]) -> Self {
        let is_needed = |provider: &&Provider| {
            let mut dependents = provider.dependents.iter();
            dependents.any(|dependent| {
                !dependent.eq_ignore_ascii_case(&provider.product)
                    && !dependent.eq_ignore_ascii_case(&provider.name)
            })
        };
        let needed = providers.iter().filter(is_needed);
        let products = needed.flat_map(|provider| [&provider.product, &provider.name]);
        Self {
            products: products.map(|product| product.to_lowercase()).collect(),
        }
    }

    pub fn contain(&self, key: &str) -> bool {
        self.products.contains(&key.to_lowercase())
    }
}
