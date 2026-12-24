use std::collections::BTreeSet;

pub fn list_names_to_remove<'image>(
    id: &'image str,
    tags: &'image BTreeSet<String>,
    digests: &'image BTreeSet<String>,
) -> Vec<&'image str> {
    let of_other_repositories = list_digests_of_other_repositories(tags, digests);
    let repositories: BTreeSet<&str> = digests.iter().map(|name| read_repository(name)).collect();
    if tags.is_empty() && repositories.len() < 2 {
        return vec![id];
    }
    let tags = tags.iter().map(String::as_str);
    tags.chain(of_other_repositories).collect()
}

pub fn list_digests_of_other_repositories<'image>(
    tags: impl IntoIterator<Item = &'image String>,
    digests: impl IntoIterator<Item = &'image String>,
) -> Vec<&'image str> {
    let named: BTreeSet<&str> = tags
        .into_iter()
        .map(|tag| read_repository_of_tag(tag))
        .collect();
    let digests = digests.into_iter().map(String::as_str);
    digests
        .filter(|digest| !named.contains(read_repository(digest)))
        .collect()
}

pub fn read_repository(digest: &str) -> &str {
    digest
        .split_once('@')
        .map_or(digest, |(repository, _)| repository)
}

pub fn read_repository_of_tag(tag: &str) -> &str {
    tag.rsplit_once(':')
        .map_or(tag, |(repository, _)| repository)
}
