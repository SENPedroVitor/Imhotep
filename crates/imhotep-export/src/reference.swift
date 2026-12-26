import SwiftUI
import Foundation
#if os(macOS)
import AppKit
#else
import UIKit
#endif

// Static visual reference, rendered by Imhotep.
struct DesignReference: View {
    private static let data = Data(base64Encoded: "__DATA__")!
    private static let label = String(decoding: Data(base64Encoded: "__LABEL__")!, as: UTF8.self)
    private var image: Image {
        #if os(macOS)
        return Image(nsImage: NSImage(data: Self.data)!)
        #else
        return Image(uiImage: UIImage(data: Self.data)!)
        #endif
    }
    var body: some View {
        image.resizable().scaledToFit().accessibilityLabel(Text(Self.label))
    }
}
