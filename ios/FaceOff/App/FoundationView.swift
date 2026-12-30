import GameCore
import SwiftUI

/// Proves that the app can call the shared Rust rules. The lobby replaces it in M4.
struct FoundationView: View {
    var body: some View {
        VStack(spacing: 8) {
            Text("FaceOff")
                .font(.largeTitle.bold())
            Text("Rust game core: \(ticksPerSecond()) ticks per second")
                .foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(red: 13 / 255, green: 13 / 255, blue: 16 / 255))
        .preferredColorScheme(.dark)
    }
}
