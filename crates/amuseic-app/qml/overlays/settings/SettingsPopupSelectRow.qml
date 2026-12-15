import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../../singletons"
import "../../components"

RowLayout {
    id: popRow
    property string title: ""
    property string subtitle: ""
    property string currentValue: ""
    property var options: []
    signal optionSelected(string value)
    Layout.fillWidth: true
    Layout.leftMargin: 14
    Layout.rightMargin: 14
    Layout.topMargin: 9
    Layout.bottomMargin: 9
    spacing: 12

    readonly property string currentLabel: {
        for (let i = 0; i < options.length; i++) {
            if (options[i].value === currentValue) return options[i].label
        }
        return options.length > 0 ? options[0].label : ""
    }

    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        Text {
            Layout.fillWidth: true
            text: popRow.title
            font.family: Typography.fontFamily
            font.pixelSize: 13
            color: Theme.systemPrimary
        }

        Text {
            visible: popRow.subtitle.length > 0
            Layout.fillWidth: true
            text: popRow.subtitle
            wrapMode: Text.WordWrap
            font.family: Typography.fontFamily
            font.pixelSize: 11
            color: Theme.systemTertiary
        }
    }

    // @style "SettingsModal Button" hover=popM.containsMouse pressed=popM.pressed radius-cap height=min:26,max:36 morph morph-ms=160
    Rectangle {
        id: popBtn
        Layout.preferredWidth: popLbl.implicitWidth + 30
        Layout.preferredHeight: 26
        radius: 6
        color: popM.containsMouse ? Theme.systemQuaternary : Theme.systemQuinary
        border.width: 1
        border.color: Theme.isDark ? "#16ffffff" : "#12000000"

        // @style "SettingsModal Button" kind=text hover=popM.containsMouse hover-fallback-base
        Text {
            id: popLbl
            anchors.left: parent.left
            anchors.leftMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            text: popRow.currentLabel
            font.family: Typography.fontFamily
            font.pixelSize: 12
            color: Theme.systemPrimary
        }

        // @style "SettingsModal Button" kind=text hover=popM.containsMouse hover-fallback-base
        Text {
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            text: "⌄"
            font.family: Typography.fontFamily
            font.pixelSize: 11
            color: Theme.systemSecondary
        }

        MouseArea {
            id: popM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: popMenu.open()
        }

        Menu {
            id: popMenu
            y: popBtn.height + 4
            width: Math.max(popBtn.width, 190)
            height: Math.min(implicitHeight, 320)
            padding: 6
            topPadding: 6
            bottomPadding: 6
            leftPadding: 6
            rightPadding: 6
            transformOrigin: Item.Top

            enter: Transition {
                ParallelAnimation {
                    NumberAnimation {
                        property: "opacity"
                        from: Theme.reducedMotion ? 1.0 : 0.0
                        to: 1.0
                        duration: Theme.reducedMotion ? 0 : Theme.animBottomSheetMs
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: Theme.bezierStandardDecelerate
                    }
                    NumberAnimation {
                        property: "scale"
                        from: Theme.reducedMotion ? 1.0 : 0.96
                        to: 1.0
                        duration: Theme.reducedMotion ? 0 : Theme.animBottomSheetMs
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: Theme.bezierEmphasizedDecelerate
                    }
                }
            }

            exit: Transition {
                ParallelAnimation {
                    NumberAnimation {
                        property: "opacity"
                        from: 1.0
                        to: 0.0
                        duration: Theme.reducedMotion ? 0 : 120
                        easing.type: Easing.OutQuad
                    }
                    NumberAnimation {
                        property: "scale"
                        from: 1.0
                        to: Theme.reducedMotion ? 1.0 : 0.96
                        duration: Theme.reducedMotion ? 0 : 120
                        easing.type: Easing.OutQuad
                    }
                }
            }

            background: Rectangle {
                id: popMenuBg
                // @style-prop ContextMenu borderRadius
                radius: 10
                // @style-prop ContextMenu background
                color: Theme.isDark ? "#eb242428" : "#f2ffffff"
                // @style-prop ContextMenu borderWidth
                border.width: 1
                // @style-prop ContextMenu borderColor
                border.color: Theme.glassMaterialInnerStroke

                // @style ContextMenu kind=shadow keep-radius
                RectShadow {
                    anchors.fill: parent
                    radius: popMenuBg.radius
                    offsetY: 6
                    blur: 20
                    spread: 0
                    color: Theme.isDark ? "#66000000" : "#22000000"
                }
            }

            Repeater {
                model: popRow.options
                MenuItem {
                    id: menuItemRoot
                    required property var modelData
                    readonly property bool isSelected: modelData.value === popRow.currentValue
                    implicitWidth: Math.max(popMenu.availableWidth, 160)
                    implicitHeight: 32
                    padding: 0
                    leftPadding: 0
                    rightPadding: 0
                    topPadding: 0
                    bottomPadding: 0
                    text: modelData.label
                    onTriggered: popRow.optionSelected(modelData.value)

                    background: Rectangle {
                        // @style-prop "ContextMenu > .item" borderRadius
                        radius: 6
                        color: menuItemRoot.highlighted
                            ? Theme.styleColor("ContextMenu > .item:hover", "background", Theme.systemQuinary)
                            : (menuItemRoot.isSelected
                                ? Theme.styleColor("ContextMenu > .item:selected", "background", Theme.isDark ? "#14ffffff" : "#0c000000")
                                : "transparent")
                    }

                    contentItem: RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 8

                        Text {
                            Layout.fillWidth: true
                            text: menuItemRoot.text
                            elide: Text.ElideRight
                            font.family: Typography.fontFamily
                            font.pixelSize: Typography.bodySize
                            font.weight: menuItemRoot.isSelected ? Font.DemiBold : Font.Normal
                            color: Theme.styleColor("ContextMenu > .item", "color", Theme.systemPrimary)
                        }

                        SvgIcon {
                            visible: menuItemRoot.isSelected
                            Layout.preferredWidth: 12
                            Layout.preferredHeight: 12
                            iconWidth: 12
                            iconHeight: 12
                            source: "qrc:/icons/check.svg"
                            iconColor: Theme.accentColor
                        }
                    }
                }
            }
        }
    }
}
