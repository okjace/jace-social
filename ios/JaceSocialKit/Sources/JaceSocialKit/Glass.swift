import SwiftUI

// Jace Social's look on iPhone: the website's "glass + glow" (server/app/globals.css) made with
// Apple's Liquid Glass. Soft green, purple and blue glows drift behind everything (JaceBackdrop);
// content sits on frosted panels (materials); controls and things that float - the tab bar,
// toolbars, the message composer, call buttons, server cards - are Liquid Glass on iOS 26 and
// frosted material before it. Everything here falls back by itself, so screens just use it.
//
// iOS 26's APIs need its SDK (Xcode 26, Swift 6.2): `#if compiler(>=6.2)` keeps older Xcodes building.

/// The glows behind every screen (the website's body::before). Follows light / dark and the accent,
/// and stays still with Reduce Motion.
struct JaceBackdrop: View {
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var drift = false

    var body: some View {
        GeometryReader { g in
            let w = g.size.width, h = g.size.height, r = max(w, h) * 0.55
            let dark = scheme == .dark
            ZStack {
                JaceColor.deep(dark)
                glow(JaceColor.green, dark ? 0.42 : 0.30, r).position(x: w * 0.12, y: h * 0.14)
                glow(JaceColor.purple, dark ? 0.38 : 0.24, r * 0.9).position(x: w * 0.92, y: h * 0.22)
                glow(JaceColor.blue, dark ? 0.26 : 0.18, r).position(x: w * 0.6, y: h * 0.95)
            }
            .offset(x: drift ? w * 0.04 : -w * 0.03, y: drift ? h * 0.02 : -h * 0.015)
            .scaleEffect(drift ? 1.08 : 1)
            // only the glows drift: a repeating withAnimation in onAppear would also animate whatever
            // else appears at that moment (it made a chat's messages fade in and out forever)
            .animation(reduceMotion ? nil : .easeInOut(duration: 24).repeatForever(autoreverses: true), value: drift)
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .onAppear {
            guard !reduceMotion else { return }
            DispatchQueue.main.async { drift = true }
        }
    }

    private func glow(_ c: Color, _ strength: Double, _ radius: CGFloat) -> some View {
        Circle()
            .fill(RadialGradient(colors: [c.opacity(strength), c.opacity(strength * 0.35), c.opacity(0)],
                                 center: .center, startRadius: 0, endRadius: radius))
            .frame(width: radius * 2, height: radius * 2)
    }
}

extension View {
    /// Liquid Glass in `shape` on iOS 26 (`interactive`: it reacts to touches, for controls);
    /// frosted material with a light edge before.
    @ViewBuilder
    func jaceGlass<S: Shape>(_ shape: S, tint: Color? = nil, interactive: Bool = false) -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            self.glassEffect(liquidGlass(tint, interactive), in: shape)
        } else {
            self.frosted(shape, tint: tint)
        }
        #else
        self.frosted(shape, tint: tint)
        #endif
    }

    /// Glass in a capsule (pills, bars, the composer).
    func jaceGlassCapsule(tint: Color? = nil, interactive: Bool = false) -> some View {
        jaceGlass(Capsule(style: .continuous), tint: tint, interactive: interactive)
    }

    /// Glass with rounded corners (cards).
    func jaceGlassCard(_ radius: CGFloat = 22, tint: Color? = nil, interactive: Bool = false) -> some View {
        jaceGlass(RoundedRectangle(cornerRadius: radius, style: .continuous), tint: tint, interactive: interactive)
    }

    /// A frosted panel for content (the website's floating panels): material, a hairline edge and a soft lift.
    func jacePanel(_ radius: CGFloat = 20) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        return self
            .background(shape.fill(.thinMaterial))
            .overlay(shape.stroke(Color.primary.opacity(0.09), lineWidth: 0.6))
            .shadow(color: .black.opacity(0.12), radius: 18, y: 8)
    }

    fileprivate func frosted<S: Shape>(_ shape: S, tint: Color?) -> some View {
        self
            .background(shape.fill(tint.map { $0.opacity(0.85) } ?? .clear))
            .background(shape.fill(.ultraThinMaterial))
            .overlay(shape.stroke(Color.white.opacity(0.14), lineWidth: 0.6))
            .shadow(color: .black.opacity(0.14), radius: 14, y: 6)
    }

    /// The main button of a screen: glass tinted with the accent on iOS 26, filled before.
    @ViewBuilder
    func jaceProminentButton() -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) { self.buttonStyle(.glassProminent) } else { self.buttonStyle(.borderedProminent) }
        #else
        self.buttonStyle(.borderedProminent)
        #endif
    }

    /// A second button: clear glass on iOS 26, bordered before.
    @ViewBuilder
    func jaceGlassButton() -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) { self.buttonStyle(.glass) } else { self.buttonStyle(.bordered) }
        #else
        self.buttonStyle(.bordered)
        #endif
    }

    /// Lists over the glows: no solid background, frosted rows.
    func jaceList() -> some View {
        self.scrollContentBackground(.hidden).background(JaceBackdrop())
    }

    /// A frosted list row (lists clip it to their rounded sections).
    func rowBg() -> some View { listRowBackground(Rectangle().fill(.thinMaterial)) }

    /// Content scrolling under the bars fades softly on iOS 26.
    @ViewBuilder
    func jaceSoftEdges() -> some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) { self.scrollEdgeEffectStyle(.soft, for: .all) } else { self }
        #else
        self
        #endif
    }
}

#if compiler(>=6.2)
@available(iOS 26.0, *)
private func liquidGlass(_ tint: Color?, _ interactive: Bool) -> Glass {
    var g = Glass.regular
    if let tint { g = g.tint(tint) }
    if interactive { g = g.interactive() }
    return g
}
#endif

/// Glass shapes near each other blend and morph together on iOS 26 (GlassEffectContainer).
struct GlassGroup<Content: View>: View {
    var spacing: CGFloat = 12
    @ViewBuilder var content: () -> Content

    var body: some View {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            GlassEffectContainer(spacing: spacing) { content() }
        } else {
            content()
        }
        #else
        content()
        #endif
    }
}

/// Jace Social's logo (the green speech bubble).
struct JaceLogo: View {
    var size: CGFloat = 72
    var body: some View {
        Image(uiImage: UIImage(named: "JaceSocialLogo", in: .module, with: nil) ?? UIImage())
            .resizable()
            .scaledToFit()
            .frame(width: size, height: size)
            .shadow(color: JaceColor.green.opacity(0.45), radius: size * 0.3)
            .accessibilityLabel("Jace Social")
    }
}

/// A small round glass button with an SF Symbol (toolbars of floating bars, the composer).
struct GlassIconButton: View {
    let icon: String
    let label: String
    var size: CGFloat = 40
    var tint: Color? = nil
    var foreground: Color = JaceColor.text
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: icon)
                .font(.system(size: size * 0.42, weight: .semibold))
                .foregroundStyle(foreground)
                .frame(width: size, height: size)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .jaceGlass(Circle(), tint: tint, interactive: true)
        .accessibilityLabel(label)
    }
}
