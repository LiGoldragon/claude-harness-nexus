{
  description = "The Claude Harness Nexus, its domain observations and translator.";

  inputs = {
    base.url = "github:LiGoldragon/build-base";
    ethos-zero = {
      url = "github:LiGoldragon/ethos-zero/6e6799526d9b9860834dc51ff77fe7a02af09fb9";
      inputs.base.follows = "base";
    };
  };

  outputs =
    { self, base, ethos-zero }:
    base.lib.workspaceOutputs {
      cargoNix = ./Cargo.nix;
      extraChecks = { pkgs, ... }: {
        generated = pkgs.runCommand "claude-harness-generated" {
          nativeBuildInputs = [ ethos-zero.packages.${pkgs.stdenv.hostPlatform.system}.ethos-zero ];
        } ''
          ethos-zero "Generate.{ [ ${./ethos}/signal.ethos ${./ethos}/meta.ethos ${./ethos}/emission.ethos ${./ethos}/library.ethos ${./ethos}/memory.ethos ] $PWD/generated }"
          diff -ru ${./claude-harness-library/src/generated} generated
          touch "$out"
        '';
      };
    };
}
