import QtQuick
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot HomePage shelves=root.shelves tracks=root.tracks isAuthenticated=root.isAuthenticated
ColumnLayout {
    id: root
    property bool isAuthenticated: false
    property string subtitle: ""
    property string editorialNotes: ""
    property string heroArtworkUrl: ""
    property var shelves: []
    property var tracks: []
    property bool pageActive: true
    property int gutter: 40
    property real scrollY: 0
    property real viewportHeight: 0

    signal itemActivated(string routePath)
    signal signInRequested()
    signal playRequested(var payload)
    signal playTrackListRequested(var tracks, int startIndex)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal seeAllRequested(var shelfPayload)

    spacing: 28

    // @style "HomePage > .card" morph
    Rectangle {
        visible: !root.isAuthenticated
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.preferredHeight: 248
        radius: 14
        color: Theme.isDark ? "#262629" : "#f5f5f7"
        border.width: 1
        border.color: Theme.navigationBorderColor

        RowLayout {
            anchors.fill: parent
            anchors.margins: 32
            spacing: 28

            Column {
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignVCenter
                spacing: 10

                // @style "HomePage > .icon"
                SvgIcon {
                    width: 120
                    height: 26
                    iconWidth: 120
                    iconHeight: 26
                    source: "qrc:/icons/apple-music-logo.svg"
                    iconColor: Theme.systemPrimary
                }

                // @style "HomePage > .title"
                Text {
                    width: parent.width
                    text: root.editorialNotes.length > 0
                        ? root.editorialNotes
                        : Strings.t("Amuseic.Home.FallbackHeadline")
                    wrapMode: Text.WordWrap
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title1Size
                    font.weight: Font.Bold
                    color: Theme.systemPrimary
                }

                // @style "HomePage > .subtitle"
                Text {
                    width: Math.min(parent.width, 540)
                    text: root.subtitle.length > 0
                        ? root.subtitle
                        : Strings.t("Amuseic.Home.FallbackSubtitle")
                    wrapMode: Text.WordWrap
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodyReducedSize
                    color: Theme.systemSecondary
                }

                Row {
                    topPadding: 6
                    spacing: 12

                    // @style "HomePage > .button" hover=signInBtnMouse.containsMouse pressed=signInBtnMouse.pressed morph
                    Rectangle {
                        width: 128
                        height: 36
                        radius: 18
                        color: signInBtnMouse.containsMouse ? Qt.darker(Theme.systemRed, 1.08) : Theme.systemRed

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("ASE.Web.Platform.Shared.AX.SignIn")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.DemiBold
                            color: "#ffffff"
                        }

                        MouseArea {
                            id: signInBtnMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: root.signInRequested()
                        }
                    }

                    Rectangle {
                        width: 140
                        height: 36
                        radius: 18
                        color: browseBtnMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                        Text {
                            anchors.centerIn: parent
                            text: Strings.t("ASE.Web.Music.New.Pageheader")
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: Font.Medium
                            color: Theme.systemPrimary
                        }

                        MouseArea {
                            id: browseBtnMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: root.itemActivated("/new")
                        }
                    }
                }
            }

            ArtworkImage {
                visible: root.width >= 680 && root.heroArtworkUrl.length > 0
                Layout.preferredWidth: 280
                Layout.preferredHeight: 184
                cornerRadius: 10
                sourceUrl: root.heroArtworkUrl
            }
        }
    }

    Rectangle {
        visible: root.isAuthenticated && root.shelves.length === 0 && root.tracks.length === 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.preferredHeight: 160
        radius: 12
        color: Theme.shelfBg
        border.width: 1
        border.color: Theme.navigationBorderColor

        ColumnLayout {
            anchors.centerIn: parent
            spacing: 6

            Text {
                Layout.alignment: Qt.AlignHCenter
                text: Strings.t("ASE.Web.Music.Home.Pageheader")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.title2Size
                font.weight: Font.DemiBold
                color: Theme.systemPrimary
            }

            Text {
                Layout.alignment: Qt.AlignHCenter
                text: Strings.t("FUSE.Onboarding.SelectionsWillInspire.ListenNow")
                font.family: Typography.fontFamily
                font.pixelSize: Typography.bodySize
                color: Theme.systemSecondary
            }
        }
    }

    CatalogPage {
        id: homeCatalog
        Layout.fillWidth: true
        visible: root.shelves.length > 0 || root.tracks.length > 0
        shelves: root.shelves
        tracks: root.tracks
        pageActive: root.pageActive
        gutter: root.gutter
        scrollY: root.scrollY
        viewportHeight: root.viewportHeight
        yOffset: homeCatalog.y
        onItemActivated: (path) => root.itemActivated(path)
        onPlayRequested: (payload) => root.playRequested(payload)
        onPlayTrackListRequested: (tracks, startIndex) => root.playTrackListRequested(tracks, startIndex)
        onContextMenuRequested: (payload, gx, gy) => root.contextMenuRequested(payload, gx, gy)
        onSeeAllRequested: (shelfPayload) => root.seeAllRequested(shelfPayload)
    }
}
