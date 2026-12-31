// Generated from EXPERIMENTAL Oreslang hardware subset
// Checked unsigned arithmetic: on overflow out_fault is 1 and out_result is 0
module ores_add8(
    input logic [7:0] in_a,
    input logic [7:0] in_b,
    output logic [7:0] out_result,
    output logic out_fault
);
    wire [8:0] t_0 = {1'b0, in_a} + {1'b0, in_b};
    assign out_fault = t_0[8];
    assign out_result = out_fault ? 8'd0 : t_0[7:0];
endmodule
