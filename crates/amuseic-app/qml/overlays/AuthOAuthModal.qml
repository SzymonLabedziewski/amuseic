import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../singletons"
import "../components"

// @slot AuthOAuthModal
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
    property bool busy: false
    property bool needs2fa: false
    property string errorText: ""
    property string currentStorefront: "us"
    property bool showManualFallback: false
    property bool wvdLoaded: false
    property string wvdInfo: ""

    signal closeRequested()
    signal appleAccountSignInRequested(string email, string password, string otp)
    signal appleAccount2faSubmitted(string code)
    signal appleAccount2faCancelled()
    signal oauthRequested()

    onNeeds2faChanged: {
        if (needs2fa) {
            apple2faInput.text = ""
            apple2faInput.forceActiveFocus()
        }
    }
    signal manualImportRequested(string token, string storefront)
    signal importWvdRequested(string path)
    signal clearWvdRequested()

    function open() {
        isOpen = true
        modalScope.forceActiveFocus()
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
            onClicked: if (!root.busy) root.close()
        }
        WheelHandler {
            acceptedDevices: PointerDevice.AllDevices
            onWheel: (wheel) => { wheel.accepted = true }
        }
    }

    FocusScope {
        id: modalScope
        anchors.fill: parent
        Keys.onEscapePressed: if (!root.busy) root.close()

        Item {
            id: dialogBox
            anchors.centerIn: parent
            width: Math.min(460, parent.width - 40)
            height: contentCol.implicitHeight + 48
            scale: root.isOpen ? 1.0 : 0.96

            Behavior on scale {
                enabled: !Theme.reducedMotion
                SpringAnimation { spring: Theme.springFast; damping: Theme.dampingFast }
            }

            RectShadow {
                radius: 14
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
                cornerRadius: 14
                sourceRect: {
                    const _deps = dialogBox.x + dialogBox.y + dialogBox.width + dialogBox.height + root.width + root.height
                    if (!root.backdropSource || root.backdropSource.width <= 0 || root.backdropSource.height <= 0) return Qt.rect(0, 0, 1, 1)
                    const pt = dialogBox.mapToItem(root.backdropSource, 0, 0)
                    return Qt.rect(pt.x, pt.y, Math.max(1, dialogBox.width), Math.max(1, dialogBox.height))
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: 14
                color: Theme.increasedContrast
                    ? Theme.pageBg
                    : (Theme.isDark ? "#c41e1e23" : "#d8f8f8fa")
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
                anchors.margins: 16
                width: 28
                height: 28
                radius: 14
                color: closeMouse.containsMouse ? Theme.systemQuinary : "transparent"

                SvgIcon {
                    anchors.centerIn: parent
                    width: 12
                    height: 12
                    iconWidth: 12
                    iconHeight: 12
                    source: "qrc:/icons/close.svg"
                    iconColor: Theme.systemSecondary
                }

                MouseArea {
                    id: closeMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: !root.busy
                    onClicked: root.close()
                }
            }

            ColumnLayout {
                id: contentCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 28
                anchors.topMargin: 36
                spacing: 14

                SvgIcon {
                    Layout.alignment: Qt.AlignHCenter
                    width: 36
                    height: 36
                    iconWidth: 36
                    iconHeight: 36
                    source: "qrc:/icons/apple-mark.svg"
                    iconColor: Theme.systemRed
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: Strings.t("ASE.Web.Platform.Shared.AX.SignIn")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.title1Size
                    font.weight: Font.Bold
                    color: Theme.systemPrimary
                }

                Text {
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: root.needs2fa
                        ? Strings.t("Amuseic.Auth.TwoFactorDescription")
                        : Strings.t("Amuseic.Auth.AppleAccountDescription")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.bodySize
                    color: Theme.systemSecondary
                }

                Rectangle {
                    visible: root.errorText.length > 0
                    Layout.fillWidth: true
                    Layout.preferredHeight: errTxt.implicitHeight + 16
                    radius: 8
                    color: "#1aff3b30"
                    border.width: 1
                    border.color: Theme.destructiveColor

                    Text {
                        id: errTxt
                        anchors.fill: parent
                        anchors.margins: 8
                        wrapMode: Text.WordWrap
                        text: root.errorText
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        color: Theme.systemRed
                    }
                }

                ColumnLayout {
                    visible: !root.needs2fa
                    Layout.fillWidth: true
                    spacing: 8

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 38
                        radius: 8
                        color: Theme.shelfBg
                        border.width: 1
                        border.color: appleEmailInput.activeFocus ? Theme.systemBlue : Theme.navigationBorderColor

                        TextInput {
                            id: appleEmailInput
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: TextInput.AlignVCenter
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodyReducedSize
                            color: Theme.systemPrimary
                            clip: true
                            enabled: !root.busy

                            Text {
                                anchors.fill: parent
                                verticalAlignment: Text.AlignVCenter
                                text: Strings.t("Amuseic.Auth.EmailPlaceholder")
                                font: parent.font
                                color: Theme.systemTertiary
                                visible: parent.text.length === 0
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 38
                        radius: 8
                        color: Theme.shelfBg
                        border.width: 1
                        border.color: applePassInput.activeFocus ? Theme.systemBlue : Theme.navigationBorderColor

                        TextInput {
                            id: applePassInput
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: TextInput.AlignVCenter
                            echoMode: TextInput.Password
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodyReducedSize
                            color: Theme.systemPrimary
                            clip: true
                            enabled: !root.busy
                            onAccepted: if (!root.busy) root.appleAccountSignInRequested(appleEmailInput.text, applePassInput.text, apple2faInput.text)

                            Text {
                                anchors.fill: parent
                                verticalAlignment: Text.AlignVCenter
                                text: Strings.t("Amuseic.Auth.PasswordPlaceholder")
                                font: parent.font
                                color: Theme.systemTertiary
                                visible: parent.text.length === 0
                            }
                        }
                    }
                }

                ColumnLayout {
                    visible: root.needs2fa
                    Layout.fillWidth: true
                    spacing: 8

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 42
                        radius: 8
                        color: Theme.shelfBg
                        border.width: 1
                        border.color: apple2faInput.activeFocus ? Theme.systemBlue : Theme.navigationBorderColor

                        TextInput {
                            id: apple2faInput
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            verticalAlignment: TextInput.AlignVCenter
                            horizontalAlignment: TextInput.AlignHCenter
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.title3Size
                            font.letterSpacing: 4
                            color: Theme.systemPrimary
                            clip: true
                            maximumLength: 6
                            onAccepted: {
                                if (text.trim().length > 0) {
                                    root.appleAccount2faSubmitted(apple2faInput.text)
                                    apple2faInput.text = ""
                                }
                            }

                            Text {
                                anchors.fill: parent
                                verticalAlignment: TextInput.AlignVCenter
                                horizontalAlignment: TextInput.AlignHCenter
                                text: "000000"
                                font: parent.font
                                color: Theme.systemTertiary
                                visible: parent.text.length === 0
                            }
                        }
                    }

                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: Strings.t("Back")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.calloutSize
                        font.weight: Font.Medium
                        color: Theme.systemBlue

                        MouseArea {
                            anchors.fill: parent
                            onClicked: root.appleAccount2faCancelled()
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 40
                    radius: 10
                    color: (root.busy && !root.needs2fa)
                        ? Theme.systemTertiary
                        : (primaryAuthMouse.containsMouse ? Qt.darker(Theme.systemRed, 1.08) : Theme.systemRed)

                    RowLayout {
                        anchors.centerIn: parent
                        spacing: 8

                        Spinner {
                            running: root.busy && !root.needs2fa
                            visible: root.busy && !root.needs2fa
                            implicitWidth: 16
                            implicitHeight: 16
                            color: "#ffffff"
                        }

                        Text {
                            text: root.needs2fa
                                ? Strings.t("Amuseic.Auth.VerifyCode")
                                : (root.busy ? Strings.t("Amuseic.Auth.Waiting") : Strings.t("ASE.Web.Platform.Shared.AX.SignIn"))
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodyReducedSize
                            font.weight: Font.DemiBold
                            color: "#ffffff"
                        }
                    }

                    MouseArea {
                        id: primaryAuthMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        enabled: !root.busy || root.needs2fa
                        onClicked: {
                            if (root.needs2fa) {
                                root.appleAccount2faSubmitted(apple2faInput.text)
                                apple2faInput.text = ""
                            } else {
                                root.appleAccountSignInRequested(appleEmailInput.text, applePassInput.text, "")
                            }
                        }
                    }
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: Strings.t("Amuseic.Auth.SignInWithWeb")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    font.weight: Font.Medium
                    color: Theme.systemBlue

                    MouseArea {
                        anchors.fill: parent
                        enabled: !root.busy
                        onClicked: root.oauthRequested()
                    }
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: root.showManualFallback
                        ? Strings.t("Amuseic.Auth.HideManual")
                        : Strings.t("Amuseic.Auth.ShowManual")
                    font.family: Typography.fontFamily
                    font.pixelSize: Typography.calloutSize
                    font.weight: Font.Medium
                    color: Theme.systemBlue

                    MouseArea {
                        anchors.fill: parent
                        onClicked: root.showManualFallback = !root.showManualFallback
                    }
                }

                ColumnLayout {
                    visible: root.showManualFallback
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        text: Strings.t("Amuseic.Auth.TokenLabel")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.caption2Size
                        font.weight: Font.DemiBold
                        color: Theme.systemSecondary
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 36
                        radius: 8
                        color: Theme.shelfBg
                        border.width: 1
                        border.color: tokenInput.activeFocus ? Theme.systemBlue : Theme.navigationBorderColor

                        TextInput {
                            id: tokenInput
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            verticalAlignment: TextInput.AlignVCenter
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.calloutSize
                            color: Theme.systemPrimary
                            clip: true
                            selectByMouse: true
                            echoMode: TextInput.Password

                            Text {
                                anchors.fill: parent
                                verticalAlignment: Text.AlignVCenter
                                text: Strings.t("Amuseic.Auth.TokenPlaceholder")
                                font: tokenInput.font
                                color: Theme.systemTertiary
                                visible: tokenInput.text.length === 0
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Rectangle {
                            Layout.preferredWidth: 92
                            Layout.preferredHeight: 34
                            radius: 8
                            color: Theme.shelfBg
                            border.width: 1
                            border.color: sfInput.activeFocus ? Theme.systemBlue : Theme.navigationBorderColor

                            TextInput {
                                id: sfInput
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                verticalAlignment: TextInput.AlignVCenter
                                text: root.currentStorefront
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.calloutSize
                                color: Theme.systemPrimary
                                maximumLength: 2
                                selectByMouse: true
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 34
                            radius: 8
                            color: importMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                            Text {
                                anchors.centerIn: parent
                                text: Strings.t("Amuseic.Auth.ImportToken")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.calloutSize
                                font.weight: Font.DemiBold
                                color: Theme.systemPrimary
                            }

                            MouseArea {
                                id: importMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: !root.busy
                                onClicked: root.manualImportRequested(tokenInput.text, sfInput.text)
                            }
                        }
                    }

                    Text {
                        Layout.topMargin: 6
                        text: root.wvdLoaded
                            ? Strings.t("Amuseic.Auth.WidevineLoaded", { info: root.wvdInfo })
                            : Strings.t("Amuseic.Auth.WidevineLabel")
                        font.family: Typography.fontFamily
                        font.pixelSize: Typography.caption2Size
                        font.weight: Font.DemiBold
                        color: root.wvdLoaded ? Theme.systemBlue : Theme.systemSecondary
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 34
                            radius: 8
                            color: Theme.shelfBg
                            border.width: 1
                            border.color: wvdInput.activeFocus ? Theme.systemBlue : Theme.navigationBorderColor

                            TextInput {
                                id: wvdInput
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                verticalAlignment: TextInput.AlignVCenter
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.calloutSize
                                color: Theme.systemPrimary
                                clip: true
                                selectByMouse: true

                                Text {
                                    anchors.fill: parent
                                    verticalAlignment: Text.AlignVCenter
                                    text: Strings.t("Amuseic.Auth.WidevinePlaceholder")
                                    font: wvdInput.font
                                    color: Theme.systemTertiary
                                    visible: wvdInput.text.length === 0
                                }
                            }
                        }

                        Rectangle {
                            Layout.preferredWidth: 84
                            Layout.preferredHeight: 34
                            radius: 8
                            color: loadWvdMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                            Text {
                                anchors.centerIn: parent
                                text: Strings.t("Amuseic.Auth.LoadWvd")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.calloutSize
                                font.weight: Font.DemiBold
                                color: Theme.systemPrimary
                            }

                            MouseArea {
                                id: loadWvdMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: root.importWvdRequested(wvdInput.text)
                            }
                        }

                        Rectangle {
                            visible: root.wvdLoaded
                            Layout.preferredWidth: 56
                            Layout.preferredHeight: 34
                            radius: 8
                            color: clearWvdMouse.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary

                            Text {
                                anchors.centerIn: parent
                                text: Strings.t("ASE.Web.Music.UpNext.Clear")
                                font.family: Typography.fontFamily
                                font.pixelSize: Typography.calloutSize
                                font.weight: Font.Medium
                                color: Theme.systemRed
                            }

                            MouseArea {
                                id: clearWvdMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: root.clearWvdRequested()
                            }
                        }
                    }
                }
            }
        }
    }
}
