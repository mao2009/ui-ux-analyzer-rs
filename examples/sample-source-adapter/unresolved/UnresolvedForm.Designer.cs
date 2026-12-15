namespace UiUxSamples
{
    partial class UnresolvedForm
    {
        private System.ComponentModel.IContainer components = null;

        private void InitializeComponent()
        {
            this.btnSave = new System.Windows.Forms.Button();
            this.SuspendLayout();
            //
            // btnSave
            //
            resources.ApplyResources(this.btnSave, "btnSave");
            this.btnSave.Name = "btnSave";
            this.btnSave.TabIndex = 1;
            //
            // UnresolvedForm
            //
            this.Controls.Add(this.btnSave);
            this.Name = "UnresolvedForm";
            this.Text = System.DateTime.Now.ToString();
            this.ResumeLayout(false);
        }

        private System.Windows.Forms.Button btnSave;
    }
}
