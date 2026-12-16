pub struct Recipe {
    pub name: &'static str,
    pub text: &'static str,
}

impl Recipe {
    pub fn purpose(&self) -> &'static str {
        self.text
            .lines()
            .skip(1)
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map_or("", |line| {
                line.split_once(". ").map_or(line, |(first, _)| first)
            })
            .trim_end_matches('.')
    }

    pub fn examples(&self) -> impl Iterator<Item = &'static str> {
        self.text
            .split("```json\n")
            .skip(1)
            .filter_map(|rest| rest.split_once("\n```").map(|(example, _)| example))
    }
}

const RECIPES: [Recipe; 6] = [
    Recipe {
        name: "pr-tour",
        text: include_str!("../recipes/pr-tour.md"),
    },
    Recipe {
        name: "review",
        text: include_str!("../recipes/review.md"),
    },
    Recipe {
        name: "prototype",
        text: include_str!("../recipes/prototype.md"),
    },
    Recipe {
        name: "extension-prototype",
        text: include_str!("../recipes/extension-prototype.md"),
    },
    Recipe {
        name: "status",
        text: include_str!("../recipes/status.md"),
    },
    Recipe {
        name: "list-and-detail",
        text: include_str!("../recipes/list-and-detail.md"),
    },
];

pub fn recipes() -> &'static [Recipe] {
    &RECIPES
}

pub fn recipe(name: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|recipe| recipe.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_recipe_has_a_title_a_purpose_and_an_example() {
        for recipe in recipes() {
            assert!(recipe.text.starts_with("## Recipe: "), "{}", recipe.name);
            assert!(recipe.purpose().starts_with("For "), "{}", recipe.name);
            assert!(!recipe.purpose().ends_with('.'), "{}", recipe.name);
            assert_eq!(recipe.examples().count(), 1, "{}", recipe.name);
        }
        assert_eq!(recipe("status").map(|recipe| recipe.name), Some("status"));
        assert!(recipe("nonsense").is_none());
    }
}
