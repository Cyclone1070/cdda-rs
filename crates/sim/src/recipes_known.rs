//! The recipes a character has been taught.
//!
//! Reference: `learned_recipes` (`src/character_crafting.cpp:28-53`). A character knows the recipes in this set, and nothing else: `knows_recipe` is a membership
//! test, so a recipe the character can make only because it can see the ingredients is **not** known, and the two questions stay apart.
//!
//! **The refusal is the interesting half.** `learn_recipe` (`:32-40`) returns without teaching anything when the recipe carries `never_learn` and the caller did not
//! ask to override it - and the reference's own dump marks **1,114 of 6,291 recipes** that way, practice recipes and companions alike. The flag arrives as an
//! argument because the recipe prototype is the caller's to look up; a `learn` that guessed would be a second opinion about what can be taught.

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
use std::collections::BTreeSet;

/// The recipes a character has been taught.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownRecipes(pub BTreeSet<String>);

/// Teaches a character a recipe, and answers whether it was taught.
///
/// Reference: `Character::learn_recipe` (`src/character_crafting.cpp:32-40`):
///
/// ```text
/// if( rec->never_learn && !override_never_learn ) return;
/// learned_recipes->include( rec );
/// ```
///
/// **The refusal is silent and complete**: nothing is added and the set is not created, so a character who was only ever offered never-learn recipes carries no component at all - the same
/// "missing means none" rule [`crate::identification`] follows. `override_never_learn` exists because **reading a book** can teach a recipe the character could not otherwise learn.
pub fn learn(
    world: &mut World,
    creature: Entity,
    recipe: &str,
    never_learn: bool,
    override_never_learn: bool,
) -> bool {
    if never_learn && !override_never_learn {
        return false;
    }
    if let Some(mut known) = world.get_mut::<KnownRecipes>(creature) {
        known.0.insert(recipe.to_owned());
        return true;
    }
    let mut known = KnownRecipes::default();
    known.0.insert(recipe.to_owned());
    world.entity_mut(creature).insert(known);
    true
}

/// Makes a character forget a recipe. Forgetting one it never knew changes nothing, which the reference also allows.
pub fn forget(world: &mut World, creature: Entity, recipe: &str) {
    if let Some(mut known) = world.get_mut::<KnownRecipes>(creature) {
        known.0.remove(recipe);
    }
}

/// Whether a character knows a recipe.
#[must_use]
pub fn knows(world: &World, creature: Entity, recipe: &str) -> bool {
    world
        .get::<KnownRecipes>(creature)
        .is_some_and(|known| known.0.contains(recipe))
}

/// Every recipe a character knows, in id order so a dump of it is stable.
#[must_use]
pub fn known(world: &World, creature: Entity) -> Vec<String> {
    world
        .get::<KnownRecipes>(creature)
        .map(|known| known.0.iter().cloned().collect())
        .unwrap_or_default()
}

/// The knowledge level a crafter needs to follow a helper's recipe: `static_cast<int>( difficulty * 0.8f )`.
///
/// Reference: `Character::get_available_recipes( crafting_inv, helpers )` (`character_crafting.cpp:169-173`), which includes a helper's learned recipe only when
/// `get_knowledge_level( r.skill_used ) >= static_cast<int>( r.get_difficulty( *this ) * 0.8f )` - the crafter must understand what the helper shows them. The
/// truncation is the reference's own: a difficulty of four asks for three levels, not four.
#[must_use]
pub fn understanding_needed(difficulty: i32) -> i32 {
    #[allow(clippy::cast_precision_loss)]
    let scaled = difficulty as f32 * 0.8;
    #[allow(clippy::cast_possible_truncation)]
    let needed = scaled as i32;
    needed
}

/// Whether a crafter can make a recipe because a helper knows it.
///
/// Reference: the same `get_available_recipes` clause (`character_crafting.cpp:160-180`). The threshold is `int( get_difficulty( crafter ) * 0.8 )`, and
/// `recipe::get_difficulty` (`recipe.cpp:60-68`) answers a **practice** recipe differently from every other one: it follows the crafter's own level clamped between the
/// practice block's bounds, so a practice recipe is measured by the level it would teach at, not by the data difficulty of zero it carries. The reference also folds in
/// a helper's **books** and the crafting group's recipes; the port has no book-derived knowledge set and no party yet, so those clauses are declared rather than invented.
#[must_use]
pub fn borrowed_recipe(
    world: &World,
    crafter: Entity,
    recipe: &cdda_content::recipes::Recipe,
    helpers: &[Entity],
) -> bool {
    if knows(world, crafter, &recipe.id) {
        return true;
    }
    let difficulty =
        recipe.difficulty_for(crate::skills_of::level_of(world, crafter, &recipe.skill));
    if crate::skills_of::knowledge_level_of(world, crafter, &recipe.skill)
        < understanding_needed(difficulty)
    {
        return false;
    }
    helpers
        .iter()
        .any(|helper| knows(world, *helper, &recipe.id))
}

/// Every recipe a book teaches a reader, in the book's own order: `item::get_available_recipes` (`item.cpp:10966-10989`) reached through
/// `Character::get_recipes_from_books` (`character_crafting.cpp:124-138`).
///
/// A book teaches the recipes whose `book_learn` names it, at the level it states, when the reader's **knowledge** in the recipe's skill reaches that level. The
/// reference first requires the book to be **identified** (`has_identified`); that gate belongs to the caller, which alone knows whether the book is known.
#[must_use]
pub fn from_a_book(
    recipes: &[cdda_content::recipes::Recipe],
    book: &str,
    knowledge: &dyn Fn(&str) -> i32,
) -> Vec<String> {
    recipes
        .iter()
        .filter(|recipe| {
            recipe
                .book_learn
                .iter()
                .any(|(kind, level)| kind == book && knowledge(&recipe.skill) >= *level)
        })
        .map(|recipe| recipe.id.clone())
        .collect()
}

/// Whether a member of a nested category is available, looking through folders at any depth.
///
/// Reference: `check_nested_has_recipes` (`character_crafting.cpp:95-109`): a member that is a folder is checked through its own members, which is why a folder of
/// folders is offered when the recipe at the bottom of it is.
fn nested_holds(
    id: &str,
    known: &std::collections::BTreeSet<&str>,
    by_id: &std::collections::BTreeMap<&str, &cdda_content::recipes::Recipe>,
) -> bool {
    let Some(recipe) = by_id.get(id) else {
        return false;
    };
    if known.contains(id) {
        return true;
    }
    recipe
        .nested
        .iter()
        .any(|member| nested_holds(member, known, by_id))
}

/// The nested categories that hold at least one recipe from `available`, at any depth.
///
/// Reference: `Character::get_available_nested` (`character_crafting.cpp:111-122`) and its recursive `check_nested_has_recipes`: a folder is shown when one of the
/// recipes it names is available, and a folder that names folders is shown when any of theirs is. The folder keeps the data's order.
#[must_use]
pub fn available_nested(
    available: &[String],
    recipes: &[cdda_content::recipes::Recipe],
) -> Vec<String> {
    let by_id: std::collections::BTreeMap<&str, &cdda_content::recipes::Recipe> = recipes
        .iter()
        .map(|recipe| (recipe.id.as_str(), recipe))
        .collect();
    let known: std::collections::BTreeSet<&str> = available.iter().map(String::as_str).collect();
    recipes
        .iter()
        .filter(|recipe| !recipe.nested.is_empty())
        .filter(|folder| {
            folder
                .nested
                .iter()
                .any(|member| nested_holds(member, &known, &by_id))
        })
        .map(|folder| folder.id.clone())
        .collect()
}

/// Every recipe a crafter can choose from: its own knowledge, what its held books teach it, and what its helpers understand.
///
/// Reference: `Character::get_available_recipes( crafting_inv, helpers )` (`character_crafting.cpp:160-180`): the character's own recipes, then the books in its inventory
/// (`get_recipes_from_books`, with `item::get_available_recipes`'s identification gate at `item.cpp:10966-10989`), then - for each helper - every recipe whose
/// `difficulty * 0.8` the helper's knowledge reaches. Each clause is already a rule here ([`known`], [`from_a_book`], [`borrowed_recipe`]); this is the set the menu
/// offers. The caller passes only the books it **has identified**, because that is a fact about the item and not about the recipe.
#[must_use]
pub fn available_recipes(
    world: &World,
    crafter: Entity,
    recipes: &[cdda_content::recipes::Recipe],
    books: &[&str],
    helpers: &[Entity],
) -> Vec<String> {
    let mut available: std::collections::BTreeSet<String> =
        known(world, crafter).into_iter().collect();
    for book in books {
        let knowledge = |skill: &str| crate::skills_of::knowledge_level_of(world, crafter, skill);
        for id in from_a_book(recipes, book, &knowledge) {
            available.insert(id);
        }
    }
    for recipe in recipes {
        if borrowed_recipe(world, crafter, recipe, helpers) {
            available.insert(recipe.id.clone());
        }
    }
    let listed: Vec<String> = available.iter().cloned().collect();
    for folder in available_nested(&listed, recipes) {
        available.insert(folder);
    }

    available.into_iter().collect()
}
