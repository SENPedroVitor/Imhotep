import SwiftUI
import Foundation
#if os(macOS)
import AppKit
#else
import UIKit
#endif

struct Design: View {
  private func ink(_ rgba: UInt32) -> Color {
    func channel(_ shift: Int) -> Double { Double((rgba >> shift) & 255) / 255 }
    return Color(.sRGB, red: channel(24), green: channel(16), blue: channel(8), opacity: channel(0))
  }
  private func bitmap(_ value: String) -> Image {
    guard let data = Data(base64Encoded: value) else { return Image(systemName: "photo") }
    #if os(macOS)
    if let image = NSImage(data: data) { return Image(nsImage: image) }
    #else
    if let image = UIImage(data: data) { return Image(uiImage: image) }
    #endif
    return Image(systemName: "photo")
  }
