use std::collections::BTreeSet;

const NO_NAMES: [&str; 2] = ["<none>:<none>", "<none>@<none>"];
const START_OF_A_DIGEST: char = '@';

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImageNames {
    pub tags: Vec<String>,
    pub digest_names: Vec<String>,
    pub digests: Vec<String>,
    pub has_a_digest_among_its_tags: bool,
}

impl ImageNames {
    pub fn read(repo_tags: Vec<String>, repo_digests: Vec<String>) -> Self {
        let is_a_name = |name: &String| !NO_NAMES.contains(&name.as_str());
        let (mut digest_names, tags): (Vec<String>, Vec<String>) = repo_tags
            .into_iter()
            .filter(is_a_name)
            .partition(|name| is_a_digest(name));
        let has_a_digest_among_its_tags = !digest_names.is_empty();
        let mut digests = digest_names.clone();
        for digest in repo_digests.into_iter().filter(is_a_name) {
            if is_a_digest(&digest) && !digests.contains(&digest) {
                digests.push(digest);
            }
        }
        let named = tags.iter().chain(&digest_names);
        let named: BTreeSet<&str> = named.map(|name| read_repository(name)).collect();
        let is_not_named = |digest: &&String| !named.contains(read_repository(digest));
        let others: Vec<String> = digests.iter().filter(is_not_named).cloned().collect();
        digest_names.extend(others);
        Self {
            tags,
            digest_names,
            digests,
            has_a_digest_among_its_tags,
        }
    }
}

pub fn is_a_digest(name: &str) -> bool {
    name.contains(START_OF_A_DIGEST)
}

pub fn read_repository(name: &str) -> &str {
    let (name, _) = name.split_once(START_OF_A_DIGEST).unwrap_or((name, ""));
    match name.rsplit_once(':') {
        Some((repository, tag)) if !tag.contains('/') => repository,
        _ => name,
    }
}

#[cfg(test)]
mod tests;
