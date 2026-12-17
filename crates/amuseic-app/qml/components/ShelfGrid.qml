import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../js/ShelfScroll.js" as ShelfScroll

// @slot ShelfGrid title=root.title items=root.items
ColumnLayout {
    id: root
    property string title: ""
    property var items: []
    property int gutter: 25
    property bool wideCards: false
    property bool showChevron: true
    property string seeAllRoute: ""
    property string headerEyebrow: ""
    property string headerArtworkUrl: ""
    property string headerArtworkKind: ""
    property bool hasAmbientBg: false
    property bool isDarkAmbient: false
    // @style-prop ShelfGrid color
    readonly property color fgPrimary: hasAmbientBg ? (isDarkAmbient ? "#ebffffff" : "#e0000000") : Theme.systemPrimary
    // @style-prop "ShelfGrid > .subtitle" color
    readonly property color fgSecondary: hasAmbientBg ? (isDarkAmbient ? "#a3ffffff" : "#8f000000") : Theme.systemSecondary
    signal itemActivated(string routePath)
    signal playRequested(var payload)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal seeAllRequested(var shelfPayload)

    readonly property bool effectiveWide: wideCards || (items.length > 0 && (items[0].aspect_ratio || "") === "wide")
    readonly property int computedCardW: effectiveWide
        ? Math.max(200, Math.floor((Math.max(width, 640) - gutter * 2 - 60) / 4.2))
        : Math.max(164, Math.floor((Math.max(width, 640) - gutter * 2 - 80) / 5.15))

    spacing: 10

    RowLayout {
        visible: root.title.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        spacing: 12

        ArtworkImage {
            visible: root.headerArtworkUrl.length > 0
            Layout.preferredWidth: 40
            Layout.preferredHeight: 40
            circular: root.headerArtworkKind === "artists"
            artistPictures: root.headerArtworkKind === "artists"
            cornerRadius: root.headerArtworkKind === "artists" ? 20 : 6
            sourceUrl: root.headerArtworkUrl
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1

            // @style "ShelfGrid > .eyebrow"
            Text {
                visible: root.headerEyebrow.length > 0
                text: root.headerEyebrow
                font.family: Typography.fontFamily
                font.pixelSize: 12
                font.weight: Font.Medium
                color: root.fgSecondary
                elide: Text.ElideRight
            }

            Item {
                Layout.fillWidth: true
                implicitHeight: shelfHeaderInner.implicitHeight

                RowLayout {
                    id: shelfHeaderInner
                    spacing: 5

                    // @style "ShelfGrid > .title"
                    Text {
                        text: root.title
                        font.family: Typography.fontFamily
                        font.pixelSize: 17
                        font.weight: Font.Bold
                        font.underline: root.showChevron && shelfHeaderMouse.containsMouse
                        color: root.fgPrimary
                        elide: Text.ElideRight
                    }

                    // @style "ShelfGrid > .icon"
                    SvgIcon {
                        visible: root.showChevron
                        Layout.preferredWidth: 10
                        Layout.preferredHeight: 10
                        iconWidth: 12
                        iconHeight: 7
                        rotation: -90
                        source: "qrc:/icons/chevron.svg"
                        iconColor: shelfHeaderMouse.containsMouse ? root.fgPrimary : root.fgSecondary
                    }
                }

                MouseArea {
                    id: shelfHeaderMouse
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    width: shelfHeaderInner.implicitWidth
                    enabled: root.showChevron && (root.items.length > 0 || root.seeAllRoute.length > 0)
                    hoverEnabled: true
                    onClicked: root.seeAllRequested({
                        title: root.title,
                        kind: root.effectiveWide ? "wide" : "lockup",
                        items: root.items,
                        tracks: [],
                        see_all_route: root.seeAllRoute
                    })
                }
            }
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.preferredHeight: root.effectiveWide
            ? Math.round(root.computedCardW * 9 / 16) + 52
            : root.computedCardW + 48

        NumberAnimation {
            id: shelfScrollAnim
            target: shelfList
            property: "contentX"
            duration: 260
            easing.type: Easing.OutCubic
        }

        function smoothScrollBy(delta) {
            ShelfScroll.smoothScrollBy(shelfList, shelfScrollAnim, delta)
        }

        ListView {
            id: shelfList
            anchors.top: parent.top
            anchors.topMargin: -12
            anchors.bottom: parent.bottom
            anchors.bottomMargin: -16
            anchors.left: parent.left
            anchors.leftMargin: Theme.sidebarBlurBleed ? -Theme.dockedLeftInset : 0
            anchors.right: parent.right
            anchors.rightMargin: Theme.sidebarBlurBleed ? -Theme.dockedRightInset : 0
            orientation: ListView.Horizontal
            spacing: 20
            leftMargin: root.gutter + (Theme.sidebarBlurBleed ? Theme.dockedLeftInset : 0)
            rightMargin: root.gutter + (Theme.sidebarBlurBleed ? Theme.dockedRightInset : 0)
            clip: true
            reuseItems: true
            cacheBuffer: 280
            model: root.items

            delegate: Item {
                required property var modelData
                width: root.computedCardW
                height: lockupCard.height + 28

                LockupCard {
                    id: lockupCard
                    y: 12
                    itemData: parent.modelData
                    cardWidth: root.computedCardW
                    hasAmbientBg: root.hasAmbientBg
                    isDarkAmbient: root.isDarkAmbient
                    onActivated: (path) => root.itemActivated(path)
                    onPlayRequested: (payload) => root.playRequested(payload)
                    onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
                }
            }
        }

        Item {
            id: shelfLeftPaddle
            anchors.left: parent.left
            anchors.leftMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: -20
            width: 28
            height: 52
            opacity: (shelfHover.hovered && !shelfList.atXBeginning) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: shelfList
                radius: 14
                variant: "thinMaterial"
                pressed: shelfLeftPaddleMouse.pressed
                active: shelfLeftPaddle.visible
            }

            SvgIcon {
                anchors.centerIn: parent
                width: 12
                height: 12
                iconWidth: 14
                iconHeight: 8
                rotation: 90
                source: "qrc:/icons/chevron.svg"
                iconColor: Theme.systemSecondary
            }

            MouseArea {
                id: shelfLeftPaddleMouse
                anchors.fill: parent
                onClicked: parent.parent.smoothScrollBy(-Math.max(360, shelfList.width * 0.72))
            }
        }

        Item {
            id: shelfRightPaddle
            anchors.right: parent.right
            anchors.rightMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: -20
            width: 28
            height: 52
            opacity: (shelfHover.hovered && !shelfList.atXEnd) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: shelfList
                radius: 14
                variant: "thinMaterial"
                pressed: shelfRightPaddleMouse.pressed
                active: shelfRightPaddle.visible
            }

            SvgIcon {
                anchors.centerIn: parent
                width: 12
                height: 12
                iconWidth: 14
                iconHeight: 8
                rotation: -90
                source: "qrc:/icons/chevron.svg"
                iconColor: Theme.systemSecondary
            }

            MouseArea {
                id: shelfRightPaddleMouse
                anchors.fill: parent
                onClicked: parent.parent.smoothScrollBy(Math.max(360, shelfList.width * 0.72))
            }
        }

        HoverHandler {
            id: shelfHover
            acceptedDevices: PointerDevice.AllDevices
        }
    }
}
