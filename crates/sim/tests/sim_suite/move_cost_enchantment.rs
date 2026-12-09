//! **A mutation that changes what a step costs**: `MOVE_COST`, added and then multiplied, inside the cost, before the body's stamina.
//!
//! Reference: `Character::run_cost` (`character.cpp:10521-10525`) runs `run_cost_effect_add( get_value_add( MOVE_COST ) )` and then
//! `run_cost_effect_mul( std::max( 0.01, 1.0 + get_value_multiply( MOVE_COST ) ) )` - the **add before the multiply**, and the multiply floored at a hundredth so no stack of
//! mutations can make a step free - and both land **before** the stamina term (`:10527-10528`) and inside the diagonal multiplication.

#![allow(clippy::float_cmp, clippy::panic)]

/// **The pair moves the price in the reference's order**: an add of ten makes a hundred-step a hundred and ten, and a multiply of minus a half makes it fifty.
#[test]
fn the_enchantment_prices_the_step() {
    let plain = cdda_sim::run_cost::run_cost(100.0, 1.0, 1.0, false, 1.0, (0.0, 0.0));
    assert_eq!(plain, 100, "**a plain body pays the square**");
    let slower = cdda_sim::run_cost::run_cost(100.0, 1.0, 1.0, false, 1.0, (10.0, 0.0));
    assert_eq!(slower, 110, "**ten more for a heavy body**");
    let quicker = cdda_sim::run_cost::run_cost(100.0, 1.0, 1.0, false, 1.0, (0.0, -0.5));
    assert_eq!(quicker, 50, "**and half the price for a fast one**");
}

/// **The add comes before the multiply**: `( 100 + 10 ) * 0.5` is fifty-five, where the other order would give sixty.
#[test]
fn the_add_comes_before_the_multiply() {
    assert_eq!(
        cdda_sim::run_cost::run_cost(100.0, 1.0, 1.0, false, 1.0, (10.0, -0.5)),
        55,
        "**add then multiply**"
    );
}

/// **No stack of mutations makes a step free**: `run_cost` floors the price at one (`character.cpp:10523`), so a body whose enchantment multiplies its price by minus fifty still pays a
/// point rather than walking for nothing - and rather than being handed a negative price, which is what the arithmetic would otherwise produce.
#[test]
fn a_step_is_never_free() {
    let free = cdda_sim::run_cost::run_cost(100.0, 1.0, 1.0, false, 1.0, (0.0, -50.0));
    assert_eq!(
        free, 1,
        "**a hundred times a hundredth, and the floor at one holds it there**"
    );
}

/// **The enchantment is inside the diagonal's own arithmetic**: a diagonal step costs `100 / sqrt2 * factor * sqrt2`, so the factor applies to the divided figure and the diagonal's
/// shape survives.
#[test]
fn the_diagonal_keeps_its_shape() {
    let straight = cdda_sim::run_cost::run_cost(100.0, 1.0, 1.0, false, 1.0, (0.0, -0.15));
    let diagonal = cdda_sim::run_cost::run_cost(100.0, 1.0, 1.0, true, 1.0, (0.0, -0.15));
    assert_eq!(straight, 85, "**a fleet body's straight step**");
    assert_eq!(
        diagonal, 85,
        "**and its diagonal, which is the same price by design**"
    );
}
