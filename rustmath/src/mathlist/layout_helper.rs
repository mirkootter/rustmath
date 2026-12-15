use crate::{
    common::font_params::{FractionParams, ScriptParams},
    layout::Node,
};

pub(super) fn attach_scripts<G: crate::common::Glyph>(
    params: &ScriptParams,
    nucleus: Option<(Node<G>, f32)>,
    subscript: Option<Node<G>>,
    superscript: Option<Node<G>>,
    is_operator: bool,
    space_after_script: f32,
) -> Node<G> {
    let (base, italic_correction) = nucleus.unzip();
    let (subscript_y, superscript_y) = calculate_script_shifts(
        params,
        base.as_ref(),
        subscript.as_ref(),
        superscript.as_ref(),
    );
    let advance = base.as_ref().map_or(0.0, |base| base.advance(false));
    let italic_correction = italic_correction.unwrap_or(0.0);
    // Large operators have room for the upper script in their advance.
    // Ordinary letters instead add their correction to the upper script.
    let (subscript_x, superscript_x) = if is_operator {
        (advance - italic_correction, advance)
    } else {
        (advance, advance + italic_correction)
    };

    let mut children = Vec::with_capacity(4);
    let mut script_right = f32::NEG_INFINITY;
    if let Some(base) = base {
        children.push((0.0, 0.0, base));
    }
    if let Some(subscript) = subscript {
        script_right = subscript_x + subscript.advance(false);
        children.push((subscript_x, subscript_y, subscript));
    }
    if let Some(superscript) = superscript {
        script_right = script_right.max(superscript_x + superscript.advance(false));
        children.push((superscript_x, superscript_y, superscript));
    }
    if space_after_script > 0.0 && script_right.is_finite() {
        children.push((script_right, 0.0, Node::Glue(space_after_script)));
    }
    Node::new_positioned(children, None)
}

fn calculate_script_shifts<G: crate::common::Glyph>(
    params: &ScriptParams,
    nucleus: Option<&Node<G>>,
    subscript: Option<&Node<G>>,
    superscript: Option<&Node<G>>,
) -> (f32, f32) {
    let mut vshift_down = params.subscript.shift_down;
    if let Some(subscript) = subscript {
        vshift_down = vshift_down.max(subscript.height(false) - params.subscript.top_max);

        // TODO: The following should only be applied on subformulars, operators, ...
        if let Some(base) = nucleus {
            vshift_down = vshift_down.max(base.depth() + params.subscript.baseline_drop_min);
        }
    }

    let mut vshift_up = params.superscript.shift_up;
    if let Some(superscript) = superscript {
        vshift_up = vshift_up.max(superscript.depth() + params.superscript.bottom_min);

        // TODO: The following should only be applied on subformulars, operators, ...
        if let Some(base) = nucleus {
            vshift_up = vshift_up.max(base.height(false) - params.superscript.baseline_drop_max);
        }
    }

    if let (Some(subscript), Some(superscript)) = (subscript, superscript) {
        let current_superscript_bottom = vshift_up - superscript.depth();
        let current_gap = current_superscript_bottom - (subscript.height(false) - vshift_down);
        let gap_diff = (params.sub_super_gap_min - current_gap).max(0.0);

        let available_rise =
            (params.super_bottom_max_with_subscript - current_superscript_bottom).max(0.0);
        let additional_shift_up = gap_diff.min(available_rise);

        vshift_up += additional_shift_up;
        vshift_down += gap_diff - additional_shift_up;
    }

    (-vshift_down, vshift_up)
}

pub fn calculate_numerator_gap<G: crate::common::Glyph>(
    axis_height: f32,
    params: &FractionParams,
    num: &Node<G>,
) -> f32 {
    let np = &params.numerator;
    let gap_after_shift = np.shift - num.depth() - (axis_height + params.rule_thickness / 2.0);
    gap_after_shift.max(np.gap_min)
}

pub fn calculate_denominator_gap<G: crate::common::Glyph>(
    axis_height: f32,
    params: &FractionParams,
    denom: &Node<G>,
) -> f32 {
    let dp = &params.denominator;
    let gap_after_shift = dp.shift - denom.height(true) + axis_height - params.rule_thickness / 2.0;
    gap_after_shift.max(dp.gap_min)
}
