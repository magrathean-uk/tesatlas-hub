// SPDX-License-Identifier: AGPL-3.0-only

import AppKit

@MainActor
enum HubModalChrome {
    static func divider() -> NSView {
        let line = HubSurfaceView(fill: .navigationGroup)
        line.heightAnchor.constraint(equalToConstant: 1).isActive = true
        return line
    }
}
