use gtk::{glib, graphene, prelude::*};

const PADDING: i32 = 8;

pub fn attach(view: &gtk::TextView, scroll: &gtk::ScrolledWindow) -> gtk::DrawingArea {
    let gutter = gtk::DrawingArea::builder()
        .visible(false)
        .can_target(false)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    gutter.add_css_class("caby-line-numbers");
    view.set_gutter(gtk::TextWindowType::Left, Some(&gutter));
    update_width(view, &gutter);

    gutter.set_draw_func(glib::clone!(
        #[weak]
        view,
        move |gutter, context, width, height| {
            let viewport_top = view.visible_rect().y();
            let (mut iter, _) = view.line_at_y(viewport_top);
            iter.set_line_offset(0);
            let layout = view.create_pango_layout(None);
            let color = gutter.color();
            let snapshot = gtk::Snapshot::new();

            // Skip wrapped display rows by advancing one document line at a time.
            for line in iter.line()..view.buffer().line_count() {
                let row = view.iter_location(&iter);
                let y = row.y() - viewport_top;
                if y >= height {
                    break;
                }
                if y + row.height() > 0 {
                    layout.set_text(&(line + 1).to_string());
                    let (label_width, label_height) = layout.pixel_size();
                    let x = width - PADDING - label_width;
                    let y = y + (row.height() - label_height) / 2;
                    snapshot.save();
                    snapshot.translate(&graphene::Point::new(x as f32, y as f32));
                    snapshot.append_layout(&layout, &color);
                    snapshot.restore();
                }
                iter.forward_line();
            }

            if let Some(node) = snapshot.to_node() {
                node.draw(context);
            }
        }
    ));

    view.buffer().connect_changed(glib::clone!(
        #[weak]
        view,
        #[weak]
        gutter,
        move |_| {
            update_width(&view, &gutter);
            gutter.queue_draw();
        }
    ));
    let adjustment = scroll.vadjustment();
    adjustment.connect_value_changed(glib::clone!(
        #[weak]
        gutter,
        move |_| gutter.queue_draw()
    ));
    adjustment.connect_changed(glib::clone!(
        #[weak]
        gutter,
        move |_| gutter.queue_draw()
    ));
    view.connect_wrap_mode_notify(glib::clone!(
        #[weak]
        gutter,
        move |_| gutter.queue_draw()
    ));

    gutter
}

fn update_width(view: &gtk::TextView, gutter: &gtk::DrawingArea) {
    let digits = view.buffer().line_count().to_string().len().max(2);
    let sample = "0".repeat(digits);
    let (width, _) = view.create_pango_layout(Some(&sample)).pixel_size();
    gutter.set_content_width(width + 2 * PADDING);
}
