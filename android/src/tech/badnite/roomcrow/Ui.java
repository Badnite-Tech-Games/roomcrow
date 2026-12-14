package tech.badnite.roomcrow;

import android.content.Context;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Tiny helpers for the programmatic dark UI. */
final class Ui {
    static final int BG = Color.rgb(15, 18, 24);
    static final int CARD = Color.rgb(30, 37, 48);
    static final int ACCENT = Color.rgb(77, 158, 255);
    static final int STROKE = Color.rgb(46, 55, 70);
    static final int TEXT = Color.rgb(240, 243, 248);
    static final int MUTED = Color.rgb(138, 149, 166);
    static final int GOOD = Color.rgb(74, 210, 149);
    static final int DANGER = Color.rgb(224, 82, 82);

    /** Keeps content out of the notch and rounded corners while the background still fills the edge. */
    static void fit(final android.view.View v) {
        final int l = v.getPaddingLeft(), t = v.getPaddingTop(), r = v.getPaddingRight(), b = v.getPaddingBottom();
        v.setOnApplyWindowInsetsListener(new android.view.View.OnApplyWindowInsetsListener() {
            @Override public android.view.WindowInsets onApplyWindowInsets(android.view.View view, android.view.WindowInsets w) {
                int il = w.getSystemWindowInsetLeft(), it = w.getSystemWindowInsetTop(), ir = w.getSystemWindowInsetRight(), ib = w.getSystemWindowInsetBottom();
                if (android.os.Build.VERSION.SDK_INT >= 28 && w.getDisplayCutout() != null) {
                    il = Math.max(il, w.getDisplayCutout().getSafeInsetLeft());
                    ir = Math.max(ir, w.getDisplayCutout().getSafeInsetRight());
                }
                view.setPadding(l + il, t + it, r + ir, b + ib);
                return w;
            }
        });
    }

    static int dp(Context c, int v) {
        return Math.round(v * c.getResources().getDisplayMetrics().density);
    }

    static GradientDrawable round(Context c, int color) {
        return round(c, color, 16, 0);
    }

    static GradientDrawable round(Context c, int color, int radiusDp, int stroke) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(dp(c, radiusDp));
        if (stroke != 0) g.setStroke(dp(c, 1), stroke);
        return g;
    }

    /** Rounded surface (20dp, thin stroke) with a touch ripple. */
    static android.graphics.drawable.Drawable card(Context c, boolean pressable) {
        GradientDrawable g = round(c, CARD, 20, STROKE);
        if (!pressable) return g;
        return new android.graphics.drawable.RippleDrawable(
                android.content.res.ColorStateList.valueOf(Color.argb(50, 255, 255, 255)), g, null);
    }

    static LinearLayout cardBox(Context c) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        int p = dp(c, 18);
        l.setPadding(p, p, p, p);
        l.setBackground(card(c, false));
        return l;
    }

    static TextView chip(Context c, String s, int color) {
        TextView t = text(c, s, 12, color);
        t.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        t.setPadding(dp(c, 10), dp(c, 3), dp(c, 10), dp(c, 3));
        t.setBackground(round(c, Color.argb(36, Color.red(color), Color.green(color), Color.blue(color)), 20, 0));
        return t;
    }

    static android.widget.ImageView logo(Context c, int sizeDp) {
        android.widget.ImageView v = new android.widget.ImageView(c);
        v.setImageResource(R.mipmap.ic_launcher);
        v.setLayoutParams(new LinearLayout.LayoutParams(dp(c, sizeDp), dp(c, sizeDp)));
        return v;
    }

    /** Three pulsing dots; animation runs only while attached. */
    static LinearLayout dots(Context c) {
        return new LinearLayout(c) {
            private final android.animation.ObjectAnimator[] an = new android.animation.ObjectAnimator[3];
            { // 3 dots
                for (int i = 0; i < 3; i++) {
                    View d = new View(getContext());
                    d.setBackground(round(getContext(), ACCENT, 4, 0));
                    LayoutParams p = new LayoutParams(dp(getContext(), 8), dp(getContext(), 8));
                    p.rightMargin = dp(getContext(), 6);
                    addView(d, p);
                    d.setAlpha(0.25f);
                    an[i] = android.animation.ObjectAnimator.ofFloat(d, "alpha", 0.25f, 1f, 0.25f);
                    an[i].setDuration(1200);
                    an[i].setStartDelay(i * 200);
                    an[i].setRepeatCount(android.animation.ValueAnimator.INFINITE);
                }
                setGravity(Gravity.CENTER_VERTICAL);
            }
            @Override protected void onAttachedToWindow() { super.onAttachedToWindow(); for (android.animation.ObjectAnimator a : an) a.start(); }
            @Override protected void onDetachedFromWindow() { for (android.animation.ObjectAnimator a : an) a.cancel(); super.onDetachedFromWindow(); }
        };
    }

    /** Label above a rounded input (accent stroke while focused). */
    static LinearLayout field(Context c, String label, final android.widget.EditText et) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        l.addView(text(c, label, 13, MUTED));
        et.setTextColor(TEXT);
        et.setHintTextColor(Color.rgb(90, 100, 116));
        et.setTextSize(18);
        et.setSingleLine(true);
        et.setMinHeight(dp(c, 56));
        et.setPadding(dp(c, 16), 0, dp(c, 16), 0);
        final Context cc = c;
        et.setBackground(round(c, BG, 14, STROKE));
        et.setOnFocusChangeListener(new View.OnFocusChangeListener() {
            @Override public void onFocusChange(View v, boolean f) { v.setBackground(round(cc, BG, 14, f ? ACCENT : STROKE)); }
        });
        l.addView(et, lp(c, 6));
        return l;
    }

    static String localIp() {
        try {
            for (java.util.Enumeration<java.net.NetworkInterface> n = java.net.NetworkInterface.getNetworkInterfaces(); n.hasMoreElements(); ) {
                java.net.NetworkInterface ni = n.nextElement();
                if (!ni.isUp() || ni.isLoopback()) continue;
                for (java.util.Enumeration<java.net.InetAddress> a = ni.getInetAddresses(); a.hasMoreElements(); ) {
                    java.net.InetAddress ia = a.nextElement();
                    if (ia instanceof java.net.Inet4Address && !ia.isLoopbackAddress()) return ia.getHostAddress();
                }
            }
        } catch (Exception ignored) { }
        return "";
    }

    static TextView text(Context c, String s, int sp, int color) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(sp);
        t.setTextColor(color);
        return t;
    }

    static Button button(Context c, String s, int color) {
        Button b = new Button(c);
        b.setText(s);
        b.setAllCaps(false);
        b.setTextSize(17);
        b.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        b.setTextColor(color == CARD ? TEXT : Color.WHITE);
        b.setMinHeight(dp(c, 56));
        b.setMinimumHeight(dp(c, 56));
        b.setStateListAnimator(null);
        b.setBackground(new android.graphics.drawable.RippleDrawable(
                android.content.res.ColorStateList.valueOf(Color.argb(60, 255, 255, 255)),
                round(c, color, 16, color == CARD ? STROKE : 0), null));
        b.setGravity(Gravity.CENTER);
        return b;
    }

    static LinearLayout.LayoutParams lp(Context c, int topDp) {
        LinearLayout.LayoutParams l = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        l.topMargin = dp(c, topDp);
        return l;
    }
}
