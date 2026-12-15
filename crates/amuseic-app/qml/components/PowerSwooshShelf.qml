import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import "../singletons"

// @slot PowerSwooshShelf title=root.title items=root.items
ColumnLayout {
    id: root
    property string title: ""
    property var items: []
    property int gutter: 40
    property bool showChevron: false
    property string seeAllRoute: ""
    signal itemActivated(string routePath)
    signal playRequested(var payload)
    signal contextMenuRequested(var payload, real gx, real gy)
    signal seeAllRequested(var shelfPayload)

    spacing: 10

    function chinBgColor(rawHex) {
        if (!rawHex || rawHex.length === 0) return "#2c2c2e"
        const c = Qt.color(rawHex)
        const lum = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
        if (lum > 0.42) return Qt.darker(c, 2.2)
        if (lum > 0.25) return Qt.darker(c, 1.55)
        return Qt.darker(c, 1.15)
    }

    function resolvedGradColor(rawHex, fallbackHex) {
        const src = (rawHex && rawHex.length > 0) ? rawHex : ((fallbackHex && fallbackHex.length > 0) ? fallbackHex : "#000000")
        const c = Qt.color(src)
        const lum = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
        return lum > 0.55 ? Qt.darker(c, 2.0) : c
    }

    function resolvedTextColor(rawHex) {
        if (!rawHex || rawHex.length === 0) return "#ffffff"
        return Qt.color(rawHex)
    }

    Item {
        visible: root.title.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: root.gutter
        Layout.rightMargin: root.gutter
        Layout.preferredHeight: swooshHdrInner.implicitHeight

        RowLayout {
            id: swooshHdrInner
            spacing: 5

            // @style "PowerSwooshShelf > .title"
            Text {
                text: root.title
                font.family: Typography.fontFamily
                font.pixelSize: 17
                font.weight: Font.Bold
                font.underline: root.showChevron && swooshHeaderMouse.containsMouse
                color: Theme.systemPrimary
                elide: Text.ElideRight
            }

            // @style "PowerSwooshShelf > .icon"
            SvgIcon {
                visible: root.showChevron
                Layout.preferredWidth: 10
                Layout.preferredHeight: 10
                iconWidth: 12
                iconHeight: 7
                rotation: -90
                source: "qrc:/icons/chevron.svg"
                iconColor: swooshHeaderMouse.containsMouse ? Theme.systemPrimary : Theme.systemSecondary
            }
        }

        MouseArea {
            id: swooshHeaderMouse
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: swooshHdrInner.implicitWidth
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
        id: listContainer
        Layout.fillWidth: true
        readonly property int computedCardWidth: Math.max(
            216,
            Math.floor((width - root.gutter * 2 - 60) / 4.18)
        )
        Layout.preferredHeight: Math.round(computedCardWidth * 4 / 3) + 12

        NumberAnimation {
            id: swooshScrollAnim
            target: swooshList
            property: "contentX"
            duration: 260
            easing.type: Easing.OutCubic
        }

        function scrollBy(delta) {
            const maxX = Math.max(0, swooshList.contentWidth - swooshList.width)
            swooshScrollAnim.stop()
            swooshScrollAnim.to = Math.max(0, Math.min(maxX, swooshList.contentX + delta))
            swooshScrollAnim.start()
        }

        ListView {
            id: swooshList
            anchors.top: parent.top
            anchors.topMargin: -16
            anchors.bottom: parent.bottom
            anchors.bottomMargin: -28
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
            model: root.items

            delegate: Item {
                visible: !ListView.view || ((x + width) >= (ListView.view.contentX - 240) && x <= (ListView.view.contentX + ListView.view.width + 240))
                id: cardRoot
                required property var modelData
                readonly property int cardW: listContainer.computedCardWidth
                readonly property int cardH: Math.round(cardW * 4 / 3)
                readonly property int chinH: Math.max(68, cardH - cardW)
                readonly property bool isTall: (modelData.aspect_ratio || "") === "tall" && (modelData.hero_artwork_url || "").length > 0
                readonly property bool hideTitle: !!(modelData.hide_title === true)
                readonly property string eyebrowText: modelData.eyebrow || ""
                readonly property color gradColor: root.resolvedGradColor(modelData.gradient_color || "", modelData.bg_color || "")
                readonly property color txtColor: root.resolvedTextColor(modelData.text_color || "")
                readonly property bool showGrad: modelData.show_legibility_gradient !== false
                readonly property bool isHovered: cardMouse.containsMouse || playBtnMouse.containsMouse || moreBtnMouse.containsMouse

                width: cardW
                height: cardH + 44

                Item {
                    id: posterCard
                    anchors.top: parent.top
                    anchors.topMargin: 16
                    width: cardRoot.cardW
                    height: cardRoot.cardH

                    Item {
                        anchors.fill: parent
                        anchors.leftMargin: cardRoot.isTall ? 6 : 5
                        anchors.rightMargin: cardRoot.isTall ? 6 : 5
                        anchors.topMargin: cardRoot.isTall ? 0 : 20

                        RectShadow {
                            radius: 10
                            offsetY: cardRoot.isTall ? 7 : 4
                            blur: cardRoot.isTall ? 16 : 20
                            color: cardRoot.isTall ? "#47000000" : "#33000000"
                        }
                    }

                    Item {
                        id: tallContent
                        anchors.fill: parent
                        visible: cardRoot.isTall

                        ArtworkImage {
                            id: tallArt
                            anchors.fill: parent
                            cornerRadius: 10
                            sourceUrl: cardRoot.isTall ? (cardRoot.modelData.hero_artwork_url || "") : ""
                            bgColor: cardRoot.modelData.bg_color || ""
                            videoUrl: cardRoot.isTall ? (cardRoot.modelData.video_url || "") : ""
                        }

                        Column {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.leftMargin: 16
                            anchors.rightMargin: 16
                            anchors.bottomMargin: 15
                            spacing: 2

                            Text {
                                width: parent.width
                                horizontalAlignment: Text.AlignLeft
                                text: cardRoot.eyebrowText
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                                color: Qt.rgba(cardRoot.txtColor.r, cardRoot.txtColor.g, cardRoot.txtColor.b, 0.84)
                                visible: text.length > 0
                            }

                            RowLayout {
                                id: psTitleRow1
                                width: parent.width
                                spacing: 4
                                visible: !cardRoot.hideTitle && (cardRoot.modelData.title || "").length > 0

                                Text {
                                    Layout.maximumWidth: Math.max(0, psTitleRow1.width - (psExplicit1.visible ? 17 : 0))
                                    horizontalAlignment: Text.AlignLeft
                                    text: cardRoot.modelData.title || ""
                                    maximumLineCount: 2
                                    wrapMode: Text.WordWrap
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 13
                                    font.weight: Font.DemiBold
                                    color: cardRoot.txtColor
                                }

                                Rectangle {
                                    id: psExplicit1
                                    visible: !!cardRoot.modelData.is_explicit
                                    Layout.preferredWidth: 13
                                    Layout.preferredHeight: 13
                                    Layout.alignment: Qt.AlignVCenter
                                    radius: 2.5
                                    color: Qt.rgba(cardRoot.txtColor.r, cardRoot.txtColor.g, cardRoot.txtColor.b, 0.7)

                                    Text {
                                        anchors.centerIn: parent
                                        text: "E"
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 9
                                        font.weight: Font.Bold
                                        color: "#000000"
                                    }
                                }

                                Item { Layout.fillWidth: true }
                            }

                            Text {
                                width: parent.width
                                horizontalAlignment: Text.AlignLeft
                                text: cardRoot.modelData.subtitle || ""
                                maximumLineCount: 2
                                wrapMode: Text.WordWrap
                                elide: Text.ElideRight
                                font.family: Typography.fontFamily
                                font.pixelSize: 12
                                color: Qt.rgba(cardRoot.txtColor.r, cardRoot.txtColor.g, cardRoot.txtColor.b, 0.88)
                                visible: text.length > 0
                            }
                        }
                    }

                    Item {
                        id: chinContent
                        anchors.fill: parent
                        visible: !cardRoot.isTall
                        layer.enabled: cardRoot.visible && !cardRoot.isTall
                        layer.smooth: true
                        layer.effect: ShaderEffect {
                            readonly property vector2d uSize: Qt.vector2d(chinContent.width, chinContent.height)
                            readonly property real uRadius: 10
                            fragmentShader: "qrc:/shaders/rounded_mask.frag.qsb"
                        }

                        Item {
                            id: chinSquareArt
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            height: cardRoot.cardW

                            ArtworkImage {
                                id: chinArt
                                anchors.fill: parent
                                cornerRadius: 0
                                sourceUrl: !cardRoot.isTall ? (cardRoot.modelData.artwork_url || "") : ""
                                bgColor: cardRoot.modelData.bg_color || ""
                                videoUrl: !cardRoot.isTall ? (cardRoot.modelData.video_url || "") : ""
                                onImageReadyChanged: if (imageReady && !cardRoot.isTall) chinReflectionSource.scheduleUpdate()
                                onSourceUrlChanged: if (!cardRoot.isTall) Qt.callLater(chinReflectionSource.scheduleUpdate)
                                onNearViewportChanged: if (nearViewport && !cardRoot.isTall) chinReflectionSource.scheduleUpdate()
                            }
                        }

                        Item {
                            id: chinBar
                            anchors.top: chinSquareArt.bottom
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            clip: true

                            Rectangle {
                                anchors.fill: parent
                                color: root.chinBgColor(cardRoot.modelData.bg_color || "")
                            }

                            ShaderEffectSource {
                                id: chinReflectionSource
                                anchors.fill: parent
                                sourceItem: (!cardRoot.isTall && cardRoot.visible && !Theme.increasedContrast) ? chinSquareArt : null
                                smooth: true
                                mipmap: false
                                live: !cardRoot.isTall && cardRoot.visible && !Theme.increasedContrast && (chinArt.shouldPlay || (!chinArt.imageReady && chinArt.nearViewport))
                                onSourceItemChanged: if (sourceItem && !live) scheduleUpdate()
                                onWidthChanged: if (sourceItem && !live) scheduleUpdate()
                                onHeightChanged: if (sourceItem && !live) scheduleUpdate()
                                visible: false
                                textureSize: Qt.size(Math.max(1, Math.round(width / 2)), Math.max(1, Math.round(height / 2)))
                                sourceRect: Qt.rect(
                                    0,
                                    Math.max(0, cardRoot.cardW - cardRoot.chinH),
                                    cardRoot.cardW,
                                    Math.min(cardRoot.cardW, cardRoot.chinH)
                                )
                            }

                            Item {
                                anchors.fill: parent
                                visible: !cardRoot.isTall && cardRoot.visible && !Theme.increasedContrast
                                transform: Scale {
                                    origin.y: chinBar.height / 2
                                    yScale: -1
                                }

                                MultiEffect {
                                    id: chinBlurPass
                                    anchors.fill: parent
                                    smooth: true
                                    source: chinReflectionSource
                                    autoPaddingEnabled: false
                                    blurEnabled: true
                                    blur: 1.0
                                    blurMax: 32
                                    blurMultiplier: 0.5
                                    saturation: 1.4
                                }
                            }

                            Rectangle {
                                anchors.fill: parent
                                color: root.chinBgColor(cardRoot.modelData.bg_color || "")
                                opacity: 0.62
                            }

                            Rectangle {
                                anchors.fill: parent
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: "#14ffffff" }
                                    GradientStop { position: 1.0; color: "#38000000" }
                                }
                            }

                            Column {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.leftMargin: 16
                                anchors.rightMargin: 16
                                spacing: 1

                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignLeft
                                    text: cardRoot.eyebrowText
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 11
                                    font.weight: Font.DemiBold
                                    color: "#d9ffffff"
                                    visible: text.length > 0
                                }

                                Item {
                                    width: parent.width
                                    height: Math.max(psTitleTxt2.implicitHeight, 15)
                                    clip: true
                                    visible: !cardRoot.hideTitle && (cardRoot.modelData.title || "").length > 0

                                    Text {
                                        id: psTitleTxt2
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: Math.min(implicitWidth, Math.max(0, parent.width - (psExplicit2.visible ? 17 : 0)))
                                        horizontalAlignment: Text.AlignLeft
                                        text: cardRoot.modelData.title || ""
                                        elide: Text.ElideRight
                                        font.family: Typography.fontFamily
                                        font.pixelSize: 13
                                        font.weight: Font.DemiBold
                                        color: "#ffffff"
                                    }

                                    Rectangle {
                                        id: psExplicit2
                                        visible: !!cardRoot.modelData.is_explicit
                                        anchors.left: psTitleTxt2.right
                                        anchors.leftMargin: 4
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 13
                                        height: 13
                                        radius: 2.5
                                        color: "#b3ffffff"

                                        Text {
                                            anchors.centerIn: parent
                                            text: "E"
                                            font.family: Typography.fontFamily
                                            font.pixelSize: 9
                                            font.weight: Font.Bold
                                            color: "#000000"
                                        }
                                    }
                                }

                                Text {
                                    width: parent.width
                                    horizontalAlignment: Text.AlignLeft
                                    text: cardRoot.modelData.subtitle || ""
                                    elide: Text.ElideRight
                                    font.family: Typography.fontFamily
                                    font.pixelSize: 12
                                    color: "#d8ffffff"
                                    visible: text.length > 0
                                }
                            }
                        }
                    }

                    MouseArea {
                        id: cardMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: (mouse) => {
                            if (mouse.button === Qt.RightButton) {
                                const pt = cardMouse.mapToGlobal(mouse.x, mouse.y)
                                root.contextMenuRequested(cardRoot.modelData, pt.x, pt.y)
                                return
                            }
                            if (cardRoot.modelData.route_path) {
                                root.itemActivated(cardRoot.modelData.route_path)
                            }
                        }
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 10
                        color: "#3333334d"
                        opacity: cardRoot.isHovered ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: 120 } }
                    }

                    Item {
                        id: swooshPlayBtn
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.rightMargin: 10
                        anchors.bottomMargin: Math.max(76, cardRoot.chinH + 10)
                        width: 34
                        height: 34
                        opacity: cardRoot.isHovered ? 1.0 : 0.0
                        visible: opacity > 0.01
                        Behavior on opacity { NumberAnimation { duration: 120 } }

                        FrostedPillBackdrop {
                            anchors.fill: parent
                            sourceItem: cardRoot.isTall ? tallContent : chinContent
                            radius: 17
                            variant: "darkPlatter"
                            hovered: playBtnMouse.containsMouse
                            active: swooshPlayBtn.visible
                        }

                        SvgIcon {
                            anchors.centerIn: parent
                            anchors.horizontalCenterOffset: 1
                            width: 14
                            height: 14
                            iconWidth: 14
                            iconHeight: 14
                            source: "qrc:/icons/play.svg"
                            iconColor: "#ffffff"
                        }

                        MouseArea {
                            id: playBtnMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onPressed: root.playRequested(cardRoot.modelData)
                        }
                    }

                    Item {
                        id: moreBtn
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 10
                        width: 30
                        height: 30
                        opacity: cardRoot.isHovered ? 1.0 : 0.0
                        visible: opacity > 0.01
                        Behavior on opacity { NumberAnimation { duration: 120 } }

                        FrostedPillBackdrop {
                            anchors.fill: parent
                            sourceItem: cardRoot.isTall ? tallContent : chinContent
                            radius: 15
                            variant: "darkPlatter"
                            hovered: moreBtnMouse.containsMouse
                            active: moreBtn.visible
                        }

                        SvgIcon {
                            anchors.centerIn: parent
                            width: 16
                            height: 16
                            iconWidth: 16
                            iconHeight: 16
                            source: "qrc:/icons/more.svg"
                            iconColor: "#ffffff"
                        }

                        MouseArea {
                            id: moreBtnMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: {
                                const pt = moreBtn.mapToGlobal(moreBtn.width / 2, moreBtn.height)
                                root.contextMenuRequested(cardRoot.modelData, pt.x, pt.y)
                            }
                        }
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 10
                        color: "transparent"
                        border.width: 1
                        border.color: Theme.glassMaterialInnerStroke
                    }
                }
            }
        }

        Item {
            id: swooshLeftPaddle
            anchors.left: parent.left
            anchors.leftMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            width: 28
            height: 52
            opacity: (swooshHover.hovered && !swooshList.atXBeginning) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 120 } }

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: swooshList
                radius: 14
                variant: "thinMaterial"
                pressed: leftPaddleMouse.pressed
                active: swooshLeftPaddle.visible
            }

            SvgIcon {
                anchors.centerIn: parent
                width: 12
                height: 12
                iconWidth: 14
                iconHeight: 8
                rotation: 90
                source: "qrc:/icons/chevron.svg"
                iconColor: Theme.systemPrimary
            }

            MouseArea {
                id: leftPaddleMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: listContainer.scrollBy(-Math.max(460, swooshList.width * 0.72))
            }
        }

        Item {
            id: swooshRightPaddle
            anchors.right: parent.right
            anchors.rightMargin: 6
            anchors.verticalCenter: parent.verticalCenter
            width: 28
            height: 52
            opacity: (swooshHover.hovered && !swooshList.atXEnd) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 120 } }

            FrostedPillBackdrop {
                anchors.fill: parent
                sourceItem: swooshList
                radius: 14
                variant: "thinMaterial"
                pressed: rightPaddleMouse.pressed
                active: swooshRightPaddle.visible
            }

            SvgIcon {
                anchors.centerIn: parent
                width: 12
                height: 12
                iconWidth: 14
                iconHeight: 8
                rotation: -90
                source: "qrc:/icons/chevron.svg"
                iconColor: Theme.systemPrimary
            }

            MouseArea {
                id: rightPaddleMouse
                anchors.fill: parent
                hoverEnabled: true
                onClicked: listContainer.scrollBy(Math.max(460, swooshList.width * 0.72))
            }
        }

        HoverHandler {
            id: swooshHover
            acceptedDevices: PointerDevice.AllDevices
        }
    }
}
