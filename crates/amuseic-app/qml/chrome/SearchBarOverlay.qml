import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot SearchBarOverlay
Item {
    id: root

    property var searchPage: null
    property Item backdropSource: null
    property int gutter: 40
    property bool loading: false
    property bool isAuthenticated: false
    property var suggestions: []
    property real scrollY: 0
    readonly property bool isScrolled: scrollY > 4
    property bool sugHovered: false
    property bool _suppressEdit: false
    readonly property alias inputActiveFocus: pageSearchInput.activeFocus

    function clearFocus() {
        pageSearchInput.focus = false
    }

    function containsWindowPoint(px, py) {
        if (!root.parent) return false
        const pPill = root.parent.mapToItem(searchPill, px, py)
        if (pPill.x >= 0 && pPill.x <= searchPill.width && pPill.y >= 0 && pPill.y <= searchPill.height) {
            return true
        }
        if (suggestionsPopup.visible) {
            const pSug = root.parent.mapToItem(suggestionsPopup, px, py)
            if (pSug.x >= 0 && pSug.x <= suggestionsPopup.width && pSug.y >= 0 && pSug.y <= suggestionsPopup.height) {
                return true
            }
        }
        return false
    }

    onVisibleChanged: {
        if (!visible) pageSearchInput.focus = false
    }

    readonly property bool inlineMode: innerContainer.width >= 660
    implicitHeight: inlineMode ? 42 : 84
    height: implicitHeight

    signal signInRequested()

    function syncFromPage() {
        if (!searchPage) return
        const nextText = searchPage.queryText || ""
        if (pageSearchInput.text !== nextText) {
            _suppressEdit = true
            pageSearchInput.text = nextText
            _suppressEdit = false
        }
    }

    onSearchPageChanged: syncFromPage()

    Connections {
        target: root.searchPage
        ignoreUnknownSignals: true
        function onQueryTextChanged() { root.syncFromPage() }
        function onFocusRequested() {
            if (!root.visible) return
            pageSearchInput.forceActiveFocus()
            pageSearchInput.selectAll()
        }
    }

    function _backdropRectFor(el) {
        if (!root.backdropSource || !el) return Qt.rect(0, 0, 1, 1)
        const bw = root.backdropSource.width
        const bh = root.backdropSource.height
        if (bw <= 0 || bh <= 0 || el.width <= 0 || el.height <= 0) return Qt.rect(0, 0, 1, 1)
        const rx = Math.max(0, Math.min(bw - 1, root.x + innerContainer.x + el.x - root.backdropSource.x))
        const ry = Math.max(0, Math.min(bh - 1, root.y + innerContainer.y + el.y - root.backdropSource.y))
        const rw = Math.max(1, Math.min(bw - rx, el.width))
        const rh = Math.max(1, Math.min(bh - ry, el.height))
        return Qt.rect(rx, ry, rw, rh)
    }

    Item {
        id: innerContainer
        x: root.gutter
        y: 0
        width: Math.max(220, root.width - root.gutter * 2)
        height: root.height

        // @style "Window Input" skip-transparent
        Rectangle {
            id: searchPill
            anchors.top: parent.top
            anchors.topMargin: 2
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(420, Math.max(220, root.inlineMode ? parent.width - 412 : parent.width))
            height: 38
            radius: 19
            color: "transparent"

            RectShadow {
                visible: opacity > 0.01
                opacity: root.isScrolled ? 1.0 : 0.0
                radius: searchPill.radius
                offsetY: 6
                blur: 22
                color: Theme.isDark ? "#59000000" : "#22000000"
                hollow: true
                Behavior on opacity {
                    NumberAnimation { duration: Theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic }
                }
            }

            GlassBackdrop {
                anchors.fill: parent
                visible: opacity > 0.01 && !Theme.increasedContrast && root.backdropSource !== null
                opacity: root.isScrolled ? 1.0 : 0.0
                sourceItem: root.backdropSource
                live: root.visible && visible && !Theme.increasedContrast && root.backdropSource !== null
                blurStrength: Theme.glassBlurStrength
                saturation: Theme.glassSaturation
                cornerRadius: searchPill.radius
                sourceRect: {
                    const _deps = root.x + root.y + root.width + innerContainer.x + searchPill.x + searchPill.y + searchPill.width + searchPill.height
                    return root._backdropRectFor(searchPill)
                }
                Behavior on opacity {
                    NumberAnimation { duration: Theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic }
                }
            }

            // @style "Window Input" focus=pageSearchInput.activeFocus keep-radius keep-color
            Rectangle {
                anchors.fill: parent
                radius: searchPill.radius
                color: root.isScrolled
                    ? (Theme.isDark ? "#99242428" : "#b8ffffff")
                    : (Theme.isDark ? "#1c1c1e" : "#ffffff")
                border.width: pageSearchInput.activeFocus ? 2 : 1
                border.color: pageSearchInput.activeFocus
                    ? Theme.systemBlue
                    : (root.isScrolled ? (Theme.isDark ? "#33ffffff" : "#24000000") : Theme.navigationBorderColor)
                Behavior on color {
                    ColorAnimation { duration: Theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic }
                }
                Behavior on border.color {
                    ColorAnimation { duration: Theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic }
                }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.IBeamCursor
                onClicked: pageSearchInput.forceActiveFocus()
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                spacing: 8

                SvgIcon {
                    Layout.preferredWidth: 15
                    Layout.preferredHeight: 15
                    iconWidth: 15
                    iconHeight: 15
                    source: "qrc:/icons/search.svg"
                    iconColor: Theme.systemSecondary
                }

                TextInput {
                    id: pageSearchInput
                    Layout.fillWidth: true
                    verticalAlignment: TextInput.AlignVCenter
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemPrimary
                    clip: true
                    selectByMouse: true
                    Keys.onEscapePressed: pageSearchInput.focus = false

                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        text: Strings.t("ASE.Web.Music.Search.Pageheader")
                        font: pageSearchInput.font
                        color: Theme.systemTertiary
                        visible: pageSearchInput.text.length === 0
                    }

                    onTextChanged: {
                        if (!root._suppressEdit && root.searchPage) {
                            root.searchPage.queryText = text
                            root.searchPage.searchEdited(text)
                        }
                    }
                    onAccepted: {
                        if (!root.searchPage) return
                        const clean = text.trim()
                        if (clean.length === 0) {
                            root.searchPage.searchCleared()
                            return
                        }
                        pageSearchInput.focus = false
                        root.searchPage.searchSubmitted(clean)
                    }
                }

                Rectangle {
                    visible: pageSearchInput.text.length > 0
                    Layout.preferredWidth: 18
                    Layout.preferredHeight: 18
                    radius: 9
                    color: clearSearchMouse.containsMouse ? Theme.systemQuinary : "transparent"

                    SvgIcon {
                        anchors.centerIn: parent
                        width: 10
                        height: 10
                        iconWidth: 10
                        iconHeight: 10
                        source: "qrc:/icons/close.svg"
                        iconColor: Theme.systemSecondary
                    }

                    MouseArea {
                        id: clearSearchMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            root._suppressEdit = true
                            pageSearchInput.text = ""
                            root._suppressEdit = false
                            if (root.searchPage) {
                                root.searchPage.queryText = ""
                                root.searchPage.searchCleared()
                            }
                            pageSearchInput.forceActiveFocus()
                        }
                    }
                }
            }
        }

        Rectangle {
            id: scopeToggle
            x: root.inlineMode
                ? (parent.width - width)
                : Math.round((parent.width - width) / 2)
            y: root.inlineMode ? 5 : 46
            width: 186
            height: 32
            radius: 16
            color: "transparent"

            RectShadow {
                visible: opacity > 0.01
                opacity: root.isScrolled ? 1.0 : 0.0
                radius: scopeToggle.radius
                offsetY: 6
                blur: 20
                color: Theme.isDark ? "#59000000" : "#1e000000"
                hollow: true
                Behavior on opacity {
                    NumberAnimation { duration: Theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic }
                }
            }

            GlassBackdrop {
                anchors.fill: parent
                visible: opacity > 0.01 && !Theme.increasedContrast && root.backdropSource !== null
                opacity: root.isScrolled ? 1.0 : 0.0
                sourceItem: root.backdropSource
                live: root.visible && visible && !Theme.increasedContrast && root.backdropSource !== null
                blurStrength: Theme.glassBlurStrength
                saturation: Theme.glassSaturation
                cornerRadius: scopeToggle.radius
                sourceRect: {
                    const _deps = root.x + root.y + root.width + innerContainer.x + scopeToggle.x + scopeToggle.y + scopeToggle.width + scopeToggle.height
                    return root._backdropRectFor(scopeToggle)
                }
                Behavior on opacity {
                    NumberAnimation { duration: Theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic }
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: scopeToggle.radius
                color: root.isScrolled
                    ? (Theme.isDark ? "#99242428" : "#b8f2f2f5")
                    : (Theme.isDark ? "#1affffff" : "#0d000000")
                border.width: root.isScrolled ? 1 : 0
                border.color: Theme.isDark ? "#28ffffff" : "#22000000"
                Behavior on color {
                    ColorAnimation { duration: Theme.reducedMotion ? 0 : 180; easing.type: Easing.OutCubic }
                }
            }

            Row {
                anchors.fill: parent
                anchors.margins: 3
                spacing: 2

                Rectangle {
                    width: 90
                    height: parent.height
                    radius: 13
                    readonly property bool selected: !root.searchPage || root.searchPage.searchScope === "apple_music"
                    color: selected
                        ? (Theme.isDark ? "#3a3a3c" : "#ffffff")
                        : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Music.AppleMusic")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: parent.selected ? Font.DemiBold : Font.Normal
                        color: Theme.systemPrimary
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            if (!root.searchPage) return
                            root.searchPage.searchScope = "apple_music"
                            root.searchPage.scopeChanged("apple_music", pageSearchInput.text.trim())
                        }
                    }
                }

                Rectangle {
                    width: 88
                    height: parent.height
                    radius: 13
                    readonly property bool selected: root.searchPage && root.searchPage.searchScope === "library"
                    opacity: root.isAuthenticated ? 1.0 : 0.65
                    color: selected
                        ? (Theme.isDark ? "#3a3a3c" : "#ffffff")
                        : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: Strings.t("ASE.Web.Music.Your.Library")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: parent.selected ? Font.DemiBold : Font.Normal
                        color: Theme.systemPrimary
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            if (!root.isAuthenticated) {
                                root.signInRequested()
                                return
                            }
                            if (!root.searchPage) return
                            root.searchPage.searchScope = "library"
                            root.searchPage.scopeChanged("library", pageSearchInput.text.trim())
                        }
                    }
                }
            }
        }

        Rectangle {
            id: suggestionsPopup
            readonly property bool popupOpen: !root.loading && root.suggestions.length > 0 && (pageSearchInput.activeFocus || root.sugHovered)
            visible: opacity > 0.01
            opacity: popupOpen ? 1.0 : 0.0
            scale: popupOpen ? 1.0 : 0.97
            enabled: popupOpen
            transformOrigin: Item.Top
            anchors.top: searchPill.bottom
            anchors.topMargin: 6
            anchors.horizontalCenter: searchPill.horizontalCenter
            width: searchPill.width
            height: Math.min(320, sugCol.implicitHeight + 12)
            radius: 12
            z: 200
            color: "transparent"

            Behavior on opacity {
                NumberAnimation {
                    duration: Theme.reducedMotion ? 0 : Theme.animBottomSheetMs
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: Theme.bezierStandardDecelerate
                }
            }
            Behavior on scale {
                enabled: !Theme.reducedMotion
                NumberAnimation {
                    duration: Theme.animBottomSheetMs
                    easing.type: Easing.BezierSpline
                    easing.bezierCurve: Theme.bezierEmphasizedDecelerate
                }
            }

            RectShadow {
                radius: 12
                offsetY: 8
                blur: 24
                color: Theme.isDark ? "#70000000" : "#26000000"
                hollow: true
            }

            GlassBackdrop {
                anchors.fill: parent
                visible: suggestionsPopup.visible && !Theme.increasedContrast && root.backdropSource !== null
                sourceItem: root.backdropSource
                live: root.visible && suggestionsPopup.visible && !Theme.increasedContrast && root.backdropSource !== null
                blurStrength: Theme.glassBlurStrength
                saturation: Theme.glassSaturation
                cornerRadius: 12
                sourceRect: {
                    const _deps = root.x + root.y + root.width + innerContainer.x + suggestionsPopup.x + suggestionsPopup.y + suggestionsPopup.width + suggestionsPopup.height
                    return root._backdropRectFor(suggestionsPopup)
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: 12
                color: Theme.isDark ? "#c4262629" : "#d8ffffff"
                border.width: 1
                border.color: Theme.isDark ? "#2affffff" : "#18000000"
            }

            HoverHandler {
                onHoveredChanged: root.sugHovered = hovered
            }

            Flickable {
                anchors.fill: parent
                anchors.margins: 6
                contentWidth: width
                contentHeight: sugCol.implicitHeight
                clip: true

                Column {
                    id: sugCol
                    width: parent.width
                    spacing: 2

                    Repeater {
                        model: suggestionsPopup.visible ? root.suggestions : []
                        delegate: Rectangle {
                            required property var modelData
                            readonly property bool isObject: typeof modelData === "object" && modelData !== null
                            readonly property bool isTerm: !isObject || (modelData.kind || "term") === "term"
                            readonly property string itemTitle: isObject ? (modelData.title || modelData.search_term || "") : String(modelData)
                            readonly property string itemSubtitle: isObject ? (modelData.subtitle || "") : ""
                            readonly property string itemArtwork: isObject ? (modelData.artwork_url || "") : ""
                            readonly property string itemRoute: isObject ? (modelData.route || "") : ""
                            readonly property string itemTerm: isObject ? (modelData.search_term || itemTitle) : String(modelData)
                            readonly property bool isArtist: isObject && (modelData.kind || "") === "artists"
                            width: sugCol.width
                            height: isTerm ? 36 : 50
                            radius: 8
                            color: sugMouse.containsMouse ? Theme.tracklistHoverColor : "transparent"

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                spacing: 10

                                SvgIcon {
                                    visible: isTerm || itemArtwork.length === 0
                                    Layout.alignment: Qt.AlignVCenter
                                    width: 13
                                    height: 13
                                    iconWidth: 13
                                    iconHeight: 13
                                    source: "qrc:/icons/search.svg"
                                    iconColor: Theme.systemSecondary
                                }

                                ArtworkImage {
                                    visible: !isTerm && itemArtwork.length > 0
                                    Layout.alignment: Qt.AlignVCenter
                                    Layout.preferredWidth: 36
                                    Layout.preferredHeight: 36
                                    sourceUrl: itemArtwork
                                    cornerRadius: 6; circular: isArtist
                                    artistPictures: isArtist
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    Layout.alignment: Qt.AlignVCenter
                                    spacing: 1

                                    Item {
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: Math.max(sugTitleTxt.implicitHeight, 15)
                                        clip: true

                                        Text {
                                            id: sugTitleTxt
                                            anchors.left: parent.left
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: Math.min(implicitWidth, Math.max(0, parent.width - (sugExplicitBadge.visible ? 19 : 0)))
                                            text: itemTitle
                                            elide: Text.ElideRight
                                            font.family: Typography.fontFamily
                                            font.pixelSize: Typography.bodySize
                                            font.weight: isTerm ? Font.Normal : Font.Medium
                                            color: Theme.systemPrimary
                                        }

                                        Rectangle {
                                            id: sugExplicitBadge
                                            visible: !isTerm && isObject && !!modelData.is_explicit
                                            anchors.left: sugTitleTxt.right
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
                                                color: Theme.isDark ? "#1c1c1e" : "#ffffff"
                                            }
                                        }
                                    }

                                    Text {
                                        visible: !isTerm && itemSubtitle.length > 0
                                        Layout.fillWidth: true
                                        text: itemSubtitle
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: Typography.subheadSize
                                        color: Theme.systemSecondary
                                    }
                                }
                            }

                            MouseArea {
                                id: sugMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    pageSearchInput.focus = false
                                    if (!root.searchPage) return
                                    if (!isTerm && itemRoute.length > 0) {
                                        const sugKind = modelData.kind || ""
                                        const sugId = modelData.id || ""
                                        const songPayload = ((sugKind === "songs" || sugKind === "library-songs") && sugId.length > 0) ? {
                                            id: sugId,
                                            kind: sugKind,
                                            title: itemTitle,
                                            subtitle: itemSubtitle,
                                            artwork_url: itemArtwork,
                                            route_path: itemRoute,
                                            is_explicit: !!modelData.is_explicit
                                        } : null
                                        root.searchPage.addRecentItem({
                                            kind: sugKind,
                                            title: itemTitle,
                                            subtitle: itemSubtitle,
                                            artwork_url: itemArtwork,
                                            route_path: itemRoute,
                                            play_payload: songPayload,
                                            is_explicit: !!modelData.is_explicit,
                                            from_library: false
                                        })
                                        root.searchPage.itemActivated(itemRoute)
                                    } else {
                                        root.searchPage.setQuery(itemTerm)
                                        root.searchPage.suggestionClicked(itemTerm)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
