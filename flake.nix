{
  description = "The Claude Harness Nexus, its domain observations and translator.";

  inputs.base.url = "github:LiGoldragon/build-base";

  outputs = { self, base }: base.lib.workspaceOutputs { cargoNix = ./Cargo.nix; };
}
