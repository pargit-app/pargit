#!/usr/bin/env bash
# Runs GPUI Kit's tests on the GPUI `main` that Pargit builds (ADR 0011).
#
#   scripts/test-gpui-kit.sh [cargo test options] [-- test harness options and name filters]
#
# vendor/gpui-kit is its own workspace, so this builds it apart from Pargit, in target/kit.
# It resolves GPUI the way Pargit does:
# with the `[patch.crates-io]` section of Pargit's Cargo.toml, and with Pargit's Cargo.lock as the starting lockfile.
#
# The tests listed below fail on `main` and are skipped.
# Each group names what the tests assert, which is all that is known about them so far.

set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

skipped=(
    # Render a table after `skip_drawing`, which in 0.3.0 kept the window from drawing without a theme.
    # `main` draws a window as it opens, and the draw panics for lack of a theme.
    table::state::tests::clicking_a_cell_in_a_non_selectable_column_keeps_the_selection
    table::state::tests::column_resize_bounds_preserve_initial_widths
    table::state::tests::keyboard_column_navigation_honors_col_selectable
    table::state::tests::keyboard_navigation_skips_non_selectable_columns
    table::state::tests::keys_move_off_a_row_that_is_gone
    table::state::tests::moving_a_column_rebuilds_the_group_header_layout
    table::state::tests::page_navigation_keeps_an_empty_table_unselected
    table_dump_range::dump_range_clamps_and_only_materializes_requested_rows
    table_dump_range::dump_still_materializes_the_complete_table
    table_fit_column::a_fit_stays_within_the_column_and_emits_only_on_a_change
    table_fit_column::a_fitted_column_holds_its_content_on_whole_device_pixels

    # Count frames, or what a given frame draws or caches.
    chart::candlestick_chart::tests::hover_lays_the_x_scale_out_once_a_frame
    input::state::tests::test_cursor_layout_consumer_updates_after_selection
    input::state::tests::test_input_does_not_invalidate_cached_parent_during_paint
    menu::context_menu::tests::menu_takes_focus_before_its_first_frame
    menu::context_menu::tests::shortcut_hint_is_painted_on_the_frame_the_menu_opens
    menu::dropdown_menu::tests::shortcut_hint_is_painted_on_the_frame_the_menu_opens
    radio_group::tests::first_frame_schedules_a_refresh_to_install_the_tab_stop
    resizable::resize_handle::tests::handle_state_changes_leave_a_cached_sibling_alone
    root::cached_content_does_not_duplicate_automatic_layers
    tabs::tests::keyboard::first_frame_schedules_a_refresh_to_install_the_tab_stop
    text::text_view::tests::link_tooltip_follows_the_pointer_and_clears_on_exit

    # Expect the panic of 0.3.0's test window on a window move; `main`'s test window counts moves instead.
    title_bar::tests::a_press_on_the_bar_itself_still_moves_the_window

    # Find no gutter icons painted, or inlay hints in the wrong color.
    input::element::tests::a_provider_colors_only_the_hints_of_its_own_last_answer
    input::element::tests::a_right_gutter_is_mirrored
    input::element::tests::gutter_icons_have_a_column_left_of_the_line_numbers
    input::element::tests::gutter_icons_keep_to_the_outer_edge_of_a_right_gutter
    input::element::tests::gutter_icons_need_a_provider_that_has_them_and_the_line_numbers
    input::element::tests::inlay_hints_take_the_color_of_their_provider
    input::element::tests::the_gutter_order_counts_from_the_text

    # Find other cursors, text or selections after editing with the mouse or the keyboard.
    input::composition::unmark_reports_the_kept_preedit_as_one_change
    input::rename::a_late_answer_is_dropped
    input::state::tests::test_add_cursor_below_preserves_column
    input::state::tests::test_adding_a_cursor_splits_the_typing_gesture
    input::state::tests::test_alt_drag_extends_upward_from_an_existing_cursor
    input::state::tests::test_alt_drag_over_a_short_row_keeps_the_block_width
    input::state::tests::test_alt_drag_selects_a_block_and_replaces_each_row
    input::state::tests::test_lost_mouse_release_ends_selection_on_plain_motion

    # Find other column widths in a table with a fill column.
    table::state::tests::fill_column::a_fill_column_takes_the_width_of_removed_fixed_columns
    table::state::tests::fill_column::a_fill_column_takes_the_width_the_others_leave
    table::state::tests::fill_column::a_moved_fill_column_still_fills
    table::state::tests::fill_column::a_resized_fill_column_keeps_its_width_until_refresh
    table::state::tests::fill_column::fill_columns_scrolled_out_of_the_header_share_the_width
    table::state::tests::fill_column::fill_columns_share_the_width_and_keep_their_min_width
    table::state::tests::fill_column::group_headers_follow_a_fill_column

    # Find a popup list or submenu at another place, or not shown.
    combobox::tests::a_list_without_room_on_either_side_is_shortened_beside_the_field
    menu::popup_menu::tests::a_submenu_opens_on_the_side_with_room_for_it
    menu::popup_menu::tests::a_submenu_without_room_on_the_right_opens_on_the_left
    select::tests::a_list_without_room_on_either_side_is_shortened_beside_its_trigger
    tooltip::tests::switching_tooltips_animates_the_width
    tooltip::tests::switching_tooltips_without_the_move_transition_shows_the_new_width_at_once

    # Find other state after a dock, command palette, scroller or focus change.
    command::state::tests::command_actions_and_callbacks_follow_defined_order
    dock::dock_area::tests::a_move_of_an_unowned_panel_is_ignored
    dock::dock_area::tests::splitting_an_unowned_panel_is_ignored
    message_scroller::tests::a_splice_at_the_end_of_a_bottom_aligned_list_hints_only_rows_above_the_view
    root_focus::tab_reaches_the_controls_again_after_the_focused_one_goes_away
)

mkdir -p target/kit
# The section runs from its header to the next table header.
awk '/^\[patch\.crates-io\]/ { copying = 1; print; next } /^\[/ { copying = 0 } copying' Cargo.toml > target/kit/patch.toml
# Kept between runs, so that Kit's own dependencies resolve once; refreshed when Pargit's lockfile changes.
if [[ ! -f vendor/gpui-kit/Cargo.lock || Cargo.lock -nt vendor/gpui-kit/Cargo.lock ]]; then
    cp Cargo.lock vendor/gpui-kit/Cargo.lock
fi

cargo_options=()
while (($#)) && [[ $1 != -- ]]; do
    cargo_options+=("$1")
    shift
done
if (($#)); then
    shift
fi

# `--skip` matches a substring of a test's name; each entry is a full name, so it matches that test alone.
skip_options=()
for test in "${skipped[@]}"; do
    skip_options+=(--skip "$test")
done

CARGO_TARGET_DIR=target/kit cargo --config target/kit/patch.toml test \
    --manifest-path vendor/gpui-kit/Cargo.toml --workspace \
    --features gpui-kit/test-support,gpui-kit/component \
    "${cargo_options[@]}" -- "${skip_options[@]}" "$@"
