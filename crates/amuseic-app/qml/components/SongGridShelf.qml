import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../js/ShelfScroll.js" as ShelfScroll

// @slot SongGridShelf title=root.title tracks=root.tracks
ColumnLayout {
    id: root
    property string title: ""
    property var tracks: []
    property int gutter: 25
    property string seeAllRoute: ""
    property bool hasAmbientBg: false
    property bool isDarkAmbient: false
    // @style-prop SongGridShelf color
    readonly property color fgPrimary: hasAmbientBg ? (isDarkAmbient ? "#ebffffff" : "#e0000000") : Theme.systemPrimary
    // @style-prop "SongGridShelf > .subtitle" color
    readonly property color fgSecondary: hasAmbientBg ? (isDarkAmbient ? "#a3ffffff" : "#8f000000") : Theme.systemSecondary
    signal playTrackListRequested(var tracks, int startIndex)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal seeAllRequested(var shelfPayload)

    readonly property var columns: {
        const cols = []
        for (let i = 0; i < tracks.length; i += 4) {
            cols.push(tracks.slice(i, i + 4))
        }
        return cols
    }

    spacing: 12

    Item {
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.preferredHeight: songGridHdrRow.implicitHeight

        RowLayout {
            id: songGridHdrRow
            spacing: 6

            // @style "SongGridShelf > .title"
            Text {
                text: root.title
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title2Size
                font.weight: Font.Bold
                font.underline: songGridHeaderMouse.containsMouse
                color: root.fgPrimary
                elide: Text.ElideRight
            }

            // @style "SongGridShelf > .icon"
            SvgIcon {
                width: 10
                height: 10
                iconWidth: 12
                iconHeight: 7
                rotation: -90
                source: "qrc:/icons/chevron.svg"
                iconColor: songGridHeaderMouse.containsMouse ? root.fgPrimary : root.fgSecondary
            }
        }

        MouseArea {
            id: songGridHeaderMouse
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: songGridHdrRow.implicitWidth
            enabled: root.tracks.length > 0 || root.seeAllRoute.length > 0
            hoverEnabled: true
            onClicked: root.seeAllRequested({
                title: root.title,
                kind: "song_grid",
                items: [],
                tracks: root.tracks,
                see_all_route: root.seeAllRoute
            })
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.preferredHeight: Math.min(4, Math.max(1, root.tracks.length)) * 55 + 16

        NumberAnimation {
            id: songGridScrollAnim
            target: songGridList
            property: "contentX"
            duration: 260
            easing.type: Easing.OutCubic
        }

        function smoothScrollBy(delta) {
            ShelfScroll.smoothScrollBy(songGridList, songGridScrollAnim, delta)
        }

        ListView {
            id: songGridList
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.leftMargin: Theme.sidebarBlurBleed ? -Theme.dockedLeftInset : 0
            anchors.right: parent.right
            anchors.rightMargin: Theme.sidebarBlurBleed ? -Theme.dockedRightInset : 0
            orientation: ListView.Horizontal
            spacing: 20
            leftMargin: root.gutter + (Theme.sidebarBlurBleed ? Theme.dockedLeftInset : 0)
            rightMargin: root.gutter + (Theme.sidebarBlurBleed ? Theme.dockedRightInset : 0)
            clip: true
            reuseItems: false
            cacheBuffer: Math.max(600, Math.round(width * 0.75))
            model: root.columns

            delegate: ColumnLayout {
                visible: !ListView.view || ((x + width) >= (ListView.view.contentX - 240) && x <= (ListView.view.contentX + ListView.view.width + 240))
                id: colRoot
                required property var modelData
                required property int index
                width: Math.max(260, Math.floor((songGridList.width - root.gutter * 2 - 40) / 3))
                spacing: 0

                Repeater {
                    model: modelData
                    delegate: Rectangle {
                        id: songGridRow
                        required property var modelData
                        required property int index
                        readonly property bool isUnavailable: !!(modelData && modelData.is_unavailable)
                        Layout.fillWidth: true
                        height: 55
                        radius: 6
                        color: (!songGridRow.isUnavailable && songRowHover.hovered) ? Theme.tracklistHoverColor : "transparent"

                        HoverHandler {
                            id: songRowHover
                        }

                        Rectangle {
                            visible: index > 0
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.leftMargin: 52
                            anchors.right: parent.right
                            height: 1
                            color: Theme.systemQuinary
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 4
                            anchors.rightMargin: 8
                            spacing: 10

                            Item {
                                width: 40
                                height: 40
                                opacity: songGridRow.isUnavailable ? 0.42 : 1.0

                                ArtworkImage {
                                    anchors.fill: parent
                                    cornerRadius: 5
                                    sourceUrl: modelData.artwork_url || ""
                            }

                            Rectangle {
                                anchors.fill: parent
                                radius: 5
                                color: "#80000000"
                                visible: !songGridRow.isUnavailable && songRowHover.hovered

                                SvgIcon {
                                    anchors.centerIn: parent
                                    width: 16
                                    height: 16
                                    iconWidth: 16
                                    iconHeight: 16
                                    source: "qrc:/icons/play.svg"
                                    iconColor: "#ffffff"
                                }
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            opacity: songGridRow.isUnavailable ? 0.42 : 1.0
                            spacing: 1

                            Item {
                                Layout.fillWidth: true
                                Layout.preferredHeight: Math.max(songGridTitleTxt.implicitHeight, 15)
                                clip: true

                                Text {
                                    id: songGridTitleTxt
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.min(implicitWidth, Math.max(0, parent.width - (songGridExplicitBadge.visible ? 18 : 0)))
                                    text: modelData.title || ""
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.bodySize
                                    font.weight: Font.Medium
                                    color: root.fgPrimary
                                }

                                Rectangle {
                                    id: songGridExplicitBadge
                                    visible: !!modelData.is_explicit
                                    anchors.left: songGridTitleTxt.right
                                    anchors.leftMargin: 5
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 13
                                    height: 13
                                    radius: 2.5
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
                                text: modelData.artist_name || ""
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.calloutSize
                                color: root.fgSecondary
                            }
                        }

                        Rectangle {
                            id: gridMoreBtn
                            width: 24
                            height: 24
                            radius: 12
                            visible: songRowHover.hovered
                            color: gridMoreMouse.containsMouse ? Theme.systemQuaternary : "transparent"

                            SvgIcon {
                                anchors.centerIn: parent
                                width: 14
                                height: 14
                                iconWidth: 14
                                iconHeight: 14
                                source: "qrc:/icons/more.svg"
                                iconColor: Theme.systemRed
                            }

                            MouseArea {
                                id: gridMoreMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: {
                                    const pt = gridMoreBtn.mapToGlobal(gridMoreBtn.width / 2, gridMoreBtn.height)
                                    root.contextMenuRequested(modelData, pt.x, pt.y)
                                }
                            }
                        }
                    }

                    MouseArea {
                        id: rowMouse
                        anchors.fill: parent
                        anchors.rightMargin: 32
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: (mouse) => {
                            if (mouse.button === Qt.RightButton) {
                                const pt = rowMouse.mapToGlobal(mouse.x, mouse.y)
                                root.contextMenuRequested(modelData, pt.x, pt.y)
                                return
                            }
                            if (songGridRow.isUnavailable) return
                            const flatIdx = colRoot.index * 4 + index
                            root.playTrackListRequested(root.tracks, flatIdx)
                        }
                    }
                }
            }
        }
        }

        Item {
            id: songGridLeftPaddle
            anchors.left: parent.left
            anchors.leftMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            width: 28
            height: 52
            opacity: (songGridHover.hovered && !songGridList.atXBeginning) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: songGridList
                radius: 14
                variant: "thinMaterial"
                pressed: songGridLeftPaddleMouse.pressed
                active: songGridLeftPaddle.visible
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
                id: songGridLeftPaddleMouse
                anchors.fill: parent
                onClicked: parent.parent.smoothScrollBy(-Math.max(330, songGridList.width * 0.72))
            }
        }

        Item {
            id: songGridRightPaddle
            anchors.right: parent.right
            anchors.rightMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            width: 28
            height: 52
            opacity: (songGridHover.hovered && !songGridList.atXEnd) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: songGridList
                radius: 14
                variant: "thinMaterial"
                pressed: songGridRightPaddleMouse.pressed
                active: songGridRightPaddle.visible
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
                id: songGridRightPaddleMouse
                anchors.fill: parent
                onClicked: parent.parent.smoothScrollBy(Math.max(330, songGridList.width * 0.72))
            }
        }

        HoverHandler {
            id: songGridHover
            acceptedDevices: PointerDevice.AllDevices
        }
    }
}
