// swift-tools-version: 5.9
import PackageDescription
let package = Package(
  name: "KotlinMultiplatformLinkedPackage",
  platforms: [
    .iOS("15.0")
  ],
  products: [
    .library(
      name: "KotlinMultiplatformLinkedPackage",
      type: .none,
      targets: ["KotlinMultiplatformLinkedPackage"]
    )
  ],
  dependencies: [
    .package(path: "subpackages/_shared"),
    .package(path: "subpackages/com_posthog_posthog_kmp_1_1_0")
  ],
  targets: [
    .target(
      name: "KotlinMultiplatformLinkedPackage",
      dependencies: [
        .product(name: "_shared", package: "_shared"),
        .product(name: "com_posthog_posthog_kmp_1_1_0", package: "com_posthog_posthog_kmp_1_1_0")
      ]
    )
  ]
)
