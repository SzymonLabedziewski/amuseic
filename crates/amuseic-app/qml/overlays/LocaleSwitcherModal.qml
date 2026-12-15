import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Basic as Basic
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot LocaleSwitcherModal
Item {
    id: root
    anchors.fill: parent
    z: Theme.zModal
    visible: opacity > 0.01
    opacity: isOpen ? 1.0 : 0.0
    enabled: isOpen

    Behavior on opacity {
        NumberAnimation { duration: Theme.reducedMotion ? 0 : 150; easing.type: Easing.OutQuad }
    }

    property bool isOpen: false
    property Item backdropSource: null
    property string currentStorefront: "us"
    property string currentLanguage: "en-GB"

    signal closeRequested()
    signal localeSelected(string storefront, string language)

    readonly property var regions: [
        {
            name: "Africa, Middle East, and India",
            locales: [
                { sf: "dz", lang: "en-GB", label: "Algeria" },
                { sf: "eg", lang: "en-GB", label: "Egypt" },
                { sf: "gh", lang: "en-GB", label: "Ghana" },
                { sf: "in", lang: "en-GB", label: "India" },
                { sf: "il", lang: "en-GB", label: "Israel" },
                { sf: "jo", lang: "en-GB", label: "Jordan" },
                { sf: "ke", lang: "en-GB", label: "Kenya" },
                { sf: "kw", lang: "en-GB", label: "Kuwait" },
                { sf: "ma", lang: "en-GB", label: "Morocco" },
                { sf: "ng", lang: "en-GB", label: "Nigeria" },
                { sf: "om", lang: "en-GB", label: "Oman" },
                { sf: "qa", lang: "en-GB", label: "Qatar" },
                { sf: "sa", lang: "en-GB", label: "Saudi Arabia" },
                { sf: "za", lang: "en-GB", label: "South Africa" },
                { sf: "ae", lang: "en-GB", label: "United Arab Emirates" }
            ]
        },
        {
            name: "Asia Pacific",
            locales: [
                { sf: "au", lang: "en-AU", label: "Australia" },
                { sf: "cn", lang: "zh-Hans-CN", label: "中国大陆" },
                { sf: "hk", lang: "zh-Hant-HK", label: "香港" },
                { sf: "id", lang: "en-GB", label: "Indonesia (English)" },
                { sf: "id", lang: "id", label: "Indonesia (Bahasa Indonesia)" },
                { sf: "jp", lang: "ja", label: "日本" },
                { sf: "kz", lang: "ru", label: "Kazakhstan (Русский)" },
                { sf: "kr", lang: "ko", label: "대한민국" },
                { sf: "my", lang: "en-GB", label: "Malaysia (English)" },
                { sf: "nz", lang: "en-NZ", label: "New Zealand" },
                { sf: "ph", lang: "en-PH", label: "Philippines" },
                { sf: "sg", lang: "en-SG", label: "Singapore" },
                { sf: "tw", lang: "zh-Hant-TW", label: "台灣" },
                { sf: "th", lang: "th", label: "Thailand" },
                { sf: "vn", lang: "vi", label: "Vietnam" }
            ]
        },
        {
            name: "Europe",
            locales: [
                { sf: "at", lang: "de-AT", label: "Österreich" },
                { sf: "be", lang: "fr-BE", label: "Belgium" },
                { sf: "cz", lang: "cs", label: "Czechia" },
                { sf: "dk", lang: "da", label: "Denmark" },
                { sf: "fi", lang: "fi", label: "Finland" },
                { sf: "fr", lang: "fr-FR", label: "France (Français)" },
                { sf: "de", lang: "de-DE", label: "Deutschland" },
                { sf: "gr", lang: "el", label: "Greece" },
                { sf: "hu", lang: "hu", label: "Hungary" },
                { sf: "ie", lang: "en-IE", label: "Ireland" },
                { sf: "it", lang: "it", label: "Italia" },
                { sf: "nl", lang: "nl", label: "Nederland" },
                { sf: "no", lang: "nb", label: "Norway" },
                { sf: "pl", lang: "pl", label: "Poland" },
                { sf: "pt", lang: "pt-PT", label: "Portugal (Português)" },
                { sf: "ru", lang: "ru", label: "Россия" },
                { sf: "es", lang: "es-ES", label: "España" },
                { sf: "se", lang: "sv", label: "Sverige" },
                { sf: "ch", lang: "de-CH", label: "Schweiz" },
                { sf: "tr", lang: "en-GB", label: "Türkiye (English)" },
                { sf: "ua", lang: "uk", label: "Ukraine" },
                { sf: "gb", lang: "en-GB", label: "United Kingdom" }
            ]
        },
        {
            name: "Latin America and the Caribbean",
            locales: [
                { sf: "ar", lang: "es-AR", label: "Argentina (Español)" },
                { sf: "br", lang: "pt-BR", label: "Brasil" },
                { sf: "cl", lang: "es-CL", label: "Chile (Español)" },
                { sf: "co", lang: "es-CO", label: "Colombia (Español)" },
                { sf: "cr", lang: "es-CR", label: "Costa Rica (Español)" },
                { sf: "do", lang: "es-DO", label: "República Dominicana" },
                { sf: "ec", lang: "es-EC", label: "Ecuador (Español)" },
                { sf: "gt", lang: "es-GT", label: "Guatemala (Español)" },
                { sf: "mx", lang: "es-MX", label: "México" },
                { sf: "pa", lang: "es-PA", label: "Panamá" },
                { sf: "pe", lang: "es-PE", label: "Perú" },
                { sf: "uy", lang: "en-GB", label: "Uruguay (English)" }
            ]
        },
        {
            name: "The United States and Canada",
            locales: [
                { sf: "ca", lang: "en-CA", label: "Canada (English)" },
                { sf: "ca", lang: "fr-CA", label: "Canada (Français)" },
                { sf: "us", lang: "en-US", label: "United States" },
                { sf: "us", lang: "es-MX", label: "Estados Unidos (Español México)" },
                { sf: "us", lang: "ar", label: "الولايات المتحدة" },
                { sf: "us", lang: "ru", label: "США" },
                { sf: "us", lang: "zh-Hans-CN", label: "美国 (简体中文)" },
                { sf: "us", lang: "fr-FR", label: "États-Unis (Français France)" },
                { sf: "us", lang: "ko", label: "미국" },
                { sf: "us", lang: "pt-BR", label: "Estados Unidos (Português Brasil)" },
                { sf: "us", lang: "vi", label: "Hoa Kỳ" },
                { sf: "us", lang: "zh-Hant-TW", label: "美國 (繁體中文台灣)" }
            ]
        }
    ]

    function open() {
        isOpen = true
        localeScope.forceActiveFocus()
    }

    function close() {
        isOpen = false
        closeRequested()
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.modalScrimColor

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
            onClicked: root.close()
        }
        WheelHandler {
            acceptedDevices: PointerDevice.AllDevices
            onWheel: (wheel) => { wheel.accepted = true }
        }
    }

    FocusScope {
        id: localeScope
        anchors.fill: parent
        Keys.onEscapePressed: root.close()

        Item {
            id: dialogCard
            anchors.centerIn: parent
            width: Math.min(990, parent.width - 50)
            height: Math.max(230, parent.height - 160)
            scale: root.isOpen ? 1.0 : 0.97

            Behavior on scale {
                enabled: !Theme.reducedMotion
                SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
            }

            RectShadow {
                radius: 10
                offsetY: 16
                blur: 44
                color: "#66000000"
                hollow: true
            }

            GlassBackdrop {
                anchors.fill: parent
                visible: root.visible && !Theme.increasedContrast && root.backdropSource !== null
                sourceItem: root.backdropSource
                live: root.visible && !Theme.increasedContrast && root.backdropSource !== null
                blurStrength: Theme.glassBlurStrength
                saturation: Theme.glassSaturation
                cornerRadius: 10
                sourceRect: {
                    const _deps = dialogCard.x + dialogCard.y + dialogCard.width + dialogCard.height + root.width + root.height
                    if (!root.backdropSource || root.backdropSource.width <= 0 || root.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                    const pt = dialogCard.mapToItem(root.backdropSource, 0, 0)
                    return Qt.rect(pt.x, pt.y, Math.max(1, dialogCard.width), Math.max(1, dialogCard.height))
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: 10
                color: Theme.increasedContrast
                    ? Theme.pageBg
                    : (Theme.isDark ? "#d41e1e23" : "#e6f8f8fa")
                border.width: 1
                border.color: Theme.glassMaterialInnerStroke
            }

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                hoverEnabled: true
            }

            Rectangle {
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.topMargin: 16
                anchors.leftMargin: 20
                width: 28
                height: 28
                radius: 14
                z: 2
                color: closeMouse.containsMouse ? Theme.systemQuinary : "transparent"

                SvgIcon {
                    anchors.centerIn: parent
                    width: 14
                    height: 14
                    iconWidth: 14
                    iconHeight: 14
                    source: "qrc:/icons/close.svg"
                    iconColor: Theme.systemSecondary
                }

                MouseArea {
                    id: closeMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: root.close()
                }
            }

            ColumnLayout {
                anchors.fill: parent
                spacing: 0

                Item {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 96

                    Text {
                        anchors.centerIn: parent
                        anchors.verticalCenterOffset: 10
                        text: Strings.t("ASE.Web.Platform.Shared.LocaleSwitcher.Heading")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.largeTitleSize
                        font.weight: Font.Bold
                        color: Theme.systemPrimary
                    }

                    Rectangle {
                        visible: regionFlick.contentY > 4
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        height: 1
                        color: Theme.navigationBorderColor
                    }
                }

                Flickable {
                    id: regionFlick
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    contentWidth: width
                    contentHeight: regionsCol.implicitHeight + 42
                    clip: true

                    ScrollBar.vertical: Basic.ScrollBar {
                        id: localeVScrollBar
                        policy: Basic.ScrollBar.AsNeeded
                        hoverEnabled: true
                        topPadding: 8
                        bottomPadding: 12
                        rightPadding: 4
                        leftPadding: 2
                        background: Item {}
                        contentItem: Rectangle {
                            implicitWidth: (localeVScrollBar.hovered || localeVScrollBar.pressed) ? 7 : 5
                            implicitHeight: 36
                            radius: width * 0.5
                            color: Theme.isDark
                                ? (localeVScrollBar.pressed ? "#a6ffffff" : (localeVScrollBar.hovered ? "#7affffff" : "#4dffffff"))
                                : (localeVScrollBar.pressed ? "#8c000000" : (localeVScrollBar.hovered ? "#66000000" : "#38000000"))
                            opacity: (localeVScrollBar.active || localeVScrollBar.hovered || localeVScrollBar.pressed) ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                            Behavior on implicitWidth { NumberAnimation { duration: 120 } }
                        }
                    }

                    ColumnLayout {
                        id: regionsCol
                        width: regionFlick.width - 100
                        x: 50
                        y: 0
                        spacing: 24

                        Repeater {
                            model: root.regions
                            delegate: ColumnLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    Layout.fillWidth: true
                                    text: modelData.name
                                    font.family: Typography.fontFamily
                                    font.pixelSize: Typography.title2Size
                                    font.weight: Font.Bold
                                    color: Theme.systemPrimary
                                }

                                GridLayout {
                                    Layout.fillWidth: true
                                    columns: regionsCol.width >= 760 ? 4 : (regionsCol.width >= 500 ? 3 : 2)
                                    columnSpacing: 16
                                    rowSpacing: 6

                                    Repeater {
                                        model: modelData.locales
                                        delegate: Rectangle {
                                            required property var modelData
                                            readonly property bool isCurrent:
                                                modelData.sf === root.currentStorefront
                                                && modelData.lang === root.currentLanguage
                                            Layout.fillWidth: true
                                            Layout.preferredHeight: 30
                                            radius: 6
                                            color: locMouse.containsMouse
                                                ? Theme.systemQuinary
                                                : (isCurrent ? Theme.navSidebarSelectedState : "transparent")

                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.leftMargin: 8
                                                anchors.rightMargin: 8
                                                spacing: 6

                                                Text {
                                                    Layout.fillWidth: true
                                                    text: modelData.label
                                                    elide: Text.ElideRight
                                                    font.family: Typography.fontFamily
                                                    font.pixelSize: Typography.bodySize
                                                    font.weight: isCurrent ? Font.DemiBold : Font.Normal
                                                    color: isCurrent ? Theme.systemRed : Theme.systemPrimary
                                                }

                                                SvgIcon {
                                                    visible: isCurrent
                                                    width: 12
                                                    height: 12
                                                    iconWidth: 12
                                                    iconHeight: 12
                                                    source: "qrc:/icons/checkmark.svg"
                                                    iconColor: Theme.systemRed
                                                }
                                            }

                                            MouseArea {
                                                id: locMouse
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                onClicked: {
                                                    root.localeSelected(modelData.sf, modelData.lang)
                                                    root.close()
                                                }
                                            }
                                        }
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.topMargin: 8
                                    height: 1
                                    color: Theme.navigationBorderColor
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
