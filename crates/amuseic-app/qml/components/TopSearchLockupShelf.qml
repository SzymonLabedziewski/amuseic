import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../js/ShelfScroll.js" as ShelfScroll

// @slot TopSearchLockupShelf title=root.title items=root.items
ColumnLayout {
    id: root
    property string title: ""
    property var items: []
    property int gutter: 40
    property bool showChevron: true
    property string seeAllRoute: ""
    signal itemActivated(string routePath)
    signal playRequested(var payload)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal seeAllRequested(var shelfPayload)

    readonly property int rowsPerCol: items.length > 3 ? 2 : 1
    readonly property var columns: {
        const cols = []
        const r = rowsPerCol
        for (let i = 0; i < items.length; i += r) {
            cols.push(items.slice(i, i + r))
        }
        return cols
    }

    function kindLabel(kind) {
        if (kind === "songs" || kind === "library-songs") return "Song"
        if (kind === "albums" || kind === "library-albums") return "Album"
        if (kind === "artists" || kind === "library-artists") return "Artist"
        if (kind === "playlists" || kind === "library-playlists") return "Playlist"
        if (kind === "music-videos") return "Music Video"
        if (kind === "stations") return "Station"
        return ""
    }

    function subtitleText(item) {
        const kl = kindLabel(item.kind || "")
        const sub = (item.subtitle || "").trim()
        if (kl.length > 0 && sub.length > 0 && sub.toLowerCase() !== kl.toLowerCase()) {
            return kl + " · " + sub
        }
        return sub.length > 0 ? sub : kl
    }

    spacing: 12

    Item {
        visible: root.title.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.preferredHeight: topSearchHdrInner.implicitHeight

        RowLayout {
            id: topSearchHdrInner
            spacing: 6

            // @style "TopSearchLockupShelf > .title"
            Text {
                text: root.title
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title2Size
                font.weight: Font.Bold
                font.underline: root.showChevron && topSearchHeaderMouse.containsMouse
                color: Theme.systemPrimary
                elide: Text.ElideRight
            }

            // @style "TopSearchLockupShelf > .icon"
            SvgIcon {
                visible: root.showChevron
                width: 10
                height: 10
                iconWidth: 12
                iconHeight: 7
                rotation: -90
                source: "qrc:/icons/chevron.svg"
                iconColor: topSearchHeaderMouse.containsMouse ? Theme.systemPrimary : Theme.systemSecondary
            }
        }

        MouseArea {
            id: topSearchHeaderMouse
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: topSearchHdrInner.implicitWidth
            enabled: root.showChevron && (root.items.length > 0 || root.seeAllRoute.length > 0)
            hoverEnabled: true
            onClicked: root.seeAllRequested({
                title: root.title,
                kind: "lockup",
                items: root.items,
                tracks: [],
                see_all_route: root.seeAllRoute
            })
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.preferredHeight: root.rowsPerCol === 2 ? 182 : 85

        NumberAnimation {
            id: topGridScrollAnim
            target: topGridList
            property: "contentX"
            duration: 260
            easing.type: Easing.OutCubic
        }

        function smoothScrollBy(delta) {
            ShelfScroll.smoothScrollBy(topGridList, topGridScrollAnim, delta)
        }

        ListView {
            id: topGridList
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.leftMargin: Theme.sidebarBlurBleed ? -Theme.dockedLeftInset : 0
            anchors.right: parent.right
            anchors.rightMargin: Theme.sidebarBlurBleed ? -Theme.dockedRightInset : 0
            orientation: ListView.Horizontal
            spacing: 14
            leftMargin: root.gutter + (Theme.sidebarBlurBleed ? Theme.dockedLeftInset : 0)
            rightMargin: root.gutter + (Theme.sidebarBlurBleed ? Theme.dockedRightInset : 0)
            clip: true
            reuseItems: false
            cacheBuffer: Math.max(600, Math.round(width * 0.75))
            model: root.columns

            delegate: ColumnLayout {
                visible: !ListView.view || ((x + width) >= (ListView.view.contentX - 240) && x <= (ListView.view.contentX + ListView.view.width + 240))
                required property var modelData
                readonly property int visCols: {
                    const avail = Math.max(240, topGridList.width - root.gutter * 2)
                    if (avail >= 1040) return 4
                    if (avail >= 740) return 3
                    return 2
                }
                width: Math.max(220, Math.floor((topGridList.width - root.gutter * 2 - (visCols - 1) * 14) / visCols))
                spacing: 12

                Repeater {
                    model: modelData
                    delegate: Rectangle {
                        id: card
                        required property var modelData
                        readonly property bool isArtist: (modelData.kind || "") === "artists" || (modelData.kind || "") === "library-artists"
                        readonly property bool canPlay: !isArtist && ((modelData.kind || "") === "songs" || (modelData.kind || "") === "albums" || (modelData.kind || "") === "playlists" || (modelData.kind || "") === "stations" || (modelData.kind || "") === "music-videos")
                        readonly property bool playOnLeftPress: (modelData.kind || "") === "songs" || (modelData.kind || "") === "library-songs"

                        Layout.fillWidth: true
                        height: 84
                        radius: 8
                        color: cardHover.containsMouse
                            ? (Theme.isDark ? "#28ffffff" : "#18000000")
                            : (Theme.isDark ? "#1affffff" : "#0e000000")
                        border.width: 1
                        border.color: Theme.isDark ? "#1affffff" : "#12000000"

                        MouseArea {
                            id: cardHover
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onPressed: (mouse) => {
                                if (mouse.button === Qt.LeftButton && card.playOnLeftPress) {
                                    root.playRequested(modelData)
                                }
                            }
                            onClicked: (mouse) => {
                                if (mouse.button === Qt.RightButton) {
                                    const g = cardHover.mapToGlobal(mouse.x, mouse.y)
                                    root.contextMenuRequested(modelData, g.x, g.y)
                                    return
                                }
                                if (card.playOnLeftPress) return
                                if (modelData.route_path) {
                                    root.itemActivated(modelData.route_path)
                                }
                            }
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 12

                            Item {
                                Layout.preferredWidth: 60
                                Layout.preferredHeight: 60

                                ArtworkImage {
                                    anchors.fill: parent
                                    cornerRadius: card.isArtist ? 30 : 7
                                    artistPictures: card.isArtist
                                    sourceUrl: modelData.artwork_url || ""
                                    bgColor: modelData.bg_color || ""
                                }

                                Rectangle {
                                    visible: card.canPlay && cardHover.containsMouse
                                    anchors.fill: parent
                                    radius: card.isArtist ? 30 : 7
                                    color: "#55000000"

                                    SvgIcon {
                                        anchors.centerIn: parent
                                        width: 16
                                        height: 16
                                        iconWidth: 16
                                        iconHeight: 16
                                        source: "qrc:/icons/play.svg"
                                        iconColor: "#ffffff"
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        onPressed: root.playRequested(modelData)
                                    }
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2

                                Item {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: topTitleText.implicitHeight

                                    Text {
                                        id: topTitleText
                                        anchors.left: parent.left
                                        anchors.top: parent.top
                                        width: Math.min(implicitWidth, Math.max(0, parent.width - (topExplicitBadge.visible ? 19 : 0)))
                                        text: modelData.title || ""
                                        elide: Text.ElideRight
                                        maximumLineCount: 2
                                        wrapMode: Text.Wrap
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 13
                                        font.weight: Font.Medium
                                        color: Theme.systemPrimary
                                    }

                                    Rectangle {
                                        id: topExplicitBadge
                                        visible: !!modelData.is_explicit
                                        anchors.left: topTitleText.right
                                        anchors.leftMargin: 5
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 14
                                        height: 14
                                        radius: 3
                                        color: Theme.systemTertiary

                                        Text {
                                            anchors.centerIn: parent
                                            text: "E"
                                            font.family: Typography.fontFamily
                                            font.pixelSize: 9
                                            font.weight: Font.Bold
                                            color: Theme.pageBg
                                        }
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: root.subtitleText(modelData)
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 12
                                    color: Theme.systemSecondary
                                }
                            }

                            Item {
                                Layout.preferredWidth: 24
                                Layout.preferredHeight: 24

                                SvgIcon {
                                    visible: card.isArtist
                                    anchors.centerIn: parent
                                    width: 10
                                    height: 10
                                    iconWidth: 12
                                    iconHeight: 7
                                    rotation: -90
                                    source: "qrc:/icons/chevron.svg"
                                    iconColor: Theme.systemSecondary
                                }

                                SvgIcon {
                                    visible: !card.isArtist
                                    anchors.centerIn: parent
                                    width: 14
                                    height: 14
                                    iconWidth: 14
                                    iconHeight: 14
                                    source: "qrc:/icons/more.svg"
                                    iconColor: moreM.containsMouse ? Theme.systemPrimary : Theme.systemSecondary
                                }

                                MouseArea {
                                    id: moreM
                                    visible: !card.isArtist
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onClicked: {
                                        const g = moreM.mapToGlobal(moreM.width / 2, moreM.height)
                                        root.contextMenuRequested(modelData, g.x, g.y)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        Item {
            id: topGridLeftPaddle
            anchors.left: parent.left
            anchors.leftMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            width: 28
            height: 52
            opacity: (topGridHover.hovered && !topGridList.atXBeginning) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: topGridList
                radius: 14
                variant: "thinMaterial"
                pressed: topGridLeftPaddleMouse.pressed
                active: topGridLeftPaddle.visible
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
                id: topGridLeftPaddleMouse
                anchors.fill: parent
                onClicked: parent.parent.smoothScrollBy(-Math.max(360, topGridList.width * 0.72))
            }
        }

        Item {
            id: topGridRightPaddle
            anchors.right: parent.right
            anchors.rightMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            width: 28
            height: 52
            opacity: (topGridHover.hovered && !topGridList.atXEnd) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: topGridList
                radius: 14
                variant: "thinMaterial"
                pressed: topGridRightPaddleMouse.pressed
                active: topGridRightPaddle.visible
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
                id: topGridRightPaddleMouse
                anchors.fill: parent
                onClicked: parent.parent.smoothScrollBy(Math.max(360, topGridList.width * 0.72))
            }
        }

        HoverHandler {
            id: topGridHover
            acceptedDevices: PointerDevice.AllDevices
        }
    }
}
